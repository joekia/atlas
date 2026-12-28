"""Talk a vibe (vibe1): a playlist out of a few words, from the songs that are in the library.

Joey, Dec 22, 2026: "Talk a vibe, build a playlist. "British vibes, like Lovejoy and Panchiko. Sad, slow."" No chat AI
is in it and no word leaves the NAS. What there is to go by:

  sound    AudioMuse has listened to every song. One of its two fingerprints (CLAP) puts sounds and words on one map, so
           "sad" can be held against a song. atlas_ro may read it since the one-off vibegrant1. Atlas keeps a copy of
           both in atlas/vibe/songs.npz, so this goes on when AudioMuse is off.
  words    the word half of that same model, as plain numbers in atlas/vibe/model/ (the one-off vibemodel1 took them out
           of AudioMuse's image). Model works them out with numpy alone: loaded in a second, dropped when nobody asks.
  facts    genres and years from beets, where an artist is from and who sings from the MusicBrainz pages Atlas
           has anyway, plays and loved songs from Navidrome's database, read when somebody asks.

read() takes the words apart into parts a person can see and switch off: "British" (where the artists are from), "like
Panchiko" (the sound of their songs), "Sad", "Slow". What it does not know goes to the model as it was written. pick()
scores every song by every part, and takes the best, few by one artist, in an order that flows.

GET api/vibe: {"ready": can it be asked, "why": why not}. It also has the model loaded, so the first answer is quick.
POST api/vibe {"words", "off": [ids of parts to leave out], "seen": [song ids not to give again], "count"}: {"parts":
  [{"id", "kind": "mood" | "words" | "genre" | "like" | "by" | "land" | "years" | "length" | "voice" | "heard", "label", "not": true
  when it is something to leave out, "off": true when it was in `off`, "none": true when nothing here is from there or
  then, and it was passed over, "guess": true for a genre no song is tagged with: the nearest in sound}], "missing": [names after "like" that are not in the library], "songs": [{"id":
  Navidrome's, "fits": [places in parts it fits best]}], "left": how many more would fit}. "An hour of" and "20 songs"
  in the words go before `count`. 400 and 503 come with {"error": words}. A POST, so that the words are in no log.

Tests: tests/test_vibe.py (the reading, and what is served) and tests/vibe_sound.py (the numbers, in Atlas's own image
from tools/nas-check.sh).
"""
import json
import math
import os
import re
import threading
import time
import unicodedata
from contextlib import closing

from atlas_plays import opened

SONGS_V = 1                  # raise it when what songs.npz holds changes: the next build then writes it anew
IDLE = 15 * 60               # the model goes after this long without a question
MOST_WORDS = 400             # letters somebody may write
COUNT, MOST = 25, 60         # how many songs an answer has, and may have
SHORT = 50                   # seconds: under it a track is no song
MINUTES = 15                 # "under 5 minutes" is about each song, "under 30 minutes" about the whole list


# ---------------------------------------------------------------- words the parts are made of
#
# A sound is a direction on the map: from what it is not towards what it is. Told against its opposite the model hears
# far more than from one description alone (tried on Joey's library: "sad" alone gave rap with a sad title).

SOUNDS = {
    "sad": (["a sad melancholic song", "sorrowful, heartbroken, gloomy music", "slow sad ballad"],
            ["a happy cheerful song", "upbeat joyful music"]),
    "happy": (["a happy cheerful song", "upbeat joyful feel-good music"], ["a sad melancholic song", "sorrowful, gloomy music"]),
    "calm": (["calm, gentle, quiet, relaxing music", "soft peaceful song"], ["loud, intense, energetic music", "aggressive heavy song"]),
    "loud": (["loud, intense, energetic music", "powerful high energy song"], ["calm, gentle, quiet, relaxing music"]),
    "angry": (["angry aggressive music with shouting", "furious heavy intense song"], ["calm, gentle, peaceful music"]),
    "slow": (["a slow tempo song", "slow, downtempo music"], ["a fast tempo song", "fast, uptempo music"]),
    "fast": (["a fast tempo song", "fast, uptempo music"], ["a slow tempo song", "slow, downtempo music"]),
    "dreamy": (["dreamy, ethereal, hazy, reverb-soaked music", "shoegaze dream pop"], ["dry, punchy, raw music"]),
    "dark": (["dark, ominous, brooding music"], ["bright, sunny, cheerful music"]),
    "bright": (["bright, warm, sunny music"], ["dark, ominous, brooding music"]),
    "tender": (["a tender romantic love ballad, soft intimate vocals", "sensual slow jam"], ["aggressive harsh music", "instrumental dance track"]),
    "dance": (["danceable groovy music with a strong beat", "club dance party track"], ["slow quiet music without drums"]),
    "acoustic": (["acoustic guitar, unplugged, no drums", "acoustic folk singer-songwriter"],
                 ["electronic synthesizer music", "distorted electric guitars"]),
    "synth": (["synthesizers, electronic keyboards, synth pads", "electronic synth music"], ["acoustic guitar, unplugged", "a rock band with electric guitars"]),
    "instrumental": (["instrumental music without vocals"], ["a song with singing, vocals"]),
    "woman": (["a song sung by a woman, female vocals"], ["a song sung by a man, male vocals"]),
    "man": (["a song sung by a man, male vocals"], ["a song sung by a woman, female vocals"]),
    "piano": (["solo piano, piano ballad", "a song led by a piano"], ["a rock band with electric guitars", "electronic beats"]),
    "strings": (["violins, cellos, string orchestra"], ["a rock band with electric guitars", "electronic beats"]),
    "horns": (["saxophone, trumpet, brass section"], ["a song without horns, guitars and synthesizers"]),
    "guitar": (["a song led by electric guitar", "guitar riffs and guitar solo"], ["electronic synthesizer music", "solo piano"]),
    "bass": (["deep heavy bass, sub bass, 808s", "a song led by its bassline"], ["thin acoustic music without bass"]),
    "drums": (["loud pounding drums, a big drum beat"], ["music without drums"]),
    "jazzy": (["jazzy music with saxophone, trumpet and brushed drums"], ["heavy rock music", "electronic dance music"]),
    "epic": (["epic, grand, cinematic orchestral music"], ["a simple quiet pop song"]),
    "summer": (["sunny feel-good indie pop song with bright guitars", "surf pop, beach party music", "a warm laid-back summer groove"], ["dark, cold, gloomy music", "ambient electronic drone"]),
    "night": (["nocturnal, moody late night music with deep bass and synths"], ["bright, sunny, cheerful music"]),
    "beats": (["lo-fi hip hop beat, mellow, instrumental, relaxed"], ["loud aggressive music", "singing, shouting"]),
    "ambient": (["ambient, drifting soundscape, soft pads", "quiet music for sleeping"], ["loud drums, a strong beat", "shouting, rapping"]),
    "gym": (["hard-hitting, pumping, adrenaline workout music", "aggressive hard beat, high energy"], ["slow, soft, quiet music"]),
    "drive": (["steady driving rhythm, open road, cruising music", "a driving motorik beat with wide guitars and synths"],
              ["slow quiet music without drums", "chaotic noise"]),
    "psychedelic": (["psychedelic, trippy, swirling, phased guitars and synths"], ["a plain simple pop song"]),
    "weird": (["experimental, strange, avant-garde, glitchy music"], ["a conventional catchy pop song"]),
    "retro": (["nostalgic, vintage, retro sounding recording", "an old song from decades ago"], ["modern polished production"]),
    "spooky": (["eerie, creepy, haunting music, horror soundtrack"], ["cheerful, warm, friendly music"]),
    "hopeful": (["uplifting, triumphant, euphoric, anthemic music", "hopeful inspiring song with a soaring chorus"], ["gloomy, hopeless, bleak music"]),
    "heavy": (["heavy distorted guitars, crushing riffs", "heavy metal, hard rock"], ["soft gentle music", "clean acoustic guitar"]),
    "funky": (["funky groove, slap bass, rhythm guitar, disco"], ["slow gloomy music", "heavy metal"]),
    "raw": (["raw, gritty, lo-fi garage recording, rough vocals"], ["polished, clean, smooth production"]),
    "choir": (["a choir singing, layered vocal harmonies"], ["instrumental music without vocals", "rapping"]),
    "rapped": (["rapping, a rapper over a beat"], ["singing", "instrumental music without vocals"]),
    "screamed": (["screaming, shouted vocals"], ["soft whispered vocals"]),
    "chip": (["chiptune, 8-bit video game music, bleeps"], ["a rock band with electric guitars", "acoustic guitar, unplugged"]),
    "catchy": (["a catchy pop song with a big singalong chorus"], ["experimental music without a melody"]),
}

# What somebody writes, and the sounds it asks for. The first word is what the part is called.
MOODS = [
    ("Sad", "sad sadder sadness melancholy melancholic gloomy depressing depressed sorrow sorrowful mournful grief tears tearful crying cry weep lonely loneliness alone miserable|feeling down|feeling blue", {"sad": 1}),
    ("Heartbroken", "heartbroken heartbreak heartache breakup|break up|broken heart|broke up|got dumped|miss her|miss him", {"sad": 1, "tender": .5}),
    ("Bittersweet", "bittersweet wistful longing yearning", {"sad": .6, "dreamy": .4, "tender": .4}),
    ("Happy", "happy happier happiness cheerful joyful joy fun playful silly|feel good|feelgood|good mood|cheer me up|cheers me up|positive", {"happy": 1}),
    ("Upbeat", "upbeat uptempo bouncy lively peppy", {"happy": .7, "fast": .6, "dance": .3}),
    ("Hopeful", "hopeful uplifting inspiring motivational motivating triumphant euphoric anthem anthems anthemic victorious|feel alive", {"hopeful": 1}),
    ("Calm", "calm calmer calming chill chilled chilling relax relaxed relaxing mellow gentle soft softer smooth quiet quieter peaceful soothing tranquil serene easygoing unwind|laid back|wind down|low key|easy going", {"calm": 1}),
    ("Cosy", "cosy cozy warm comforting fireplace blanket", {"calm": .7, "acoustic": .5, "bright": .4}),
    ("Energetic", "energetic energy energizing hype hyped pumped intense loud louder powerful banger bangers explosive wild psyched|high energy|turn up|pump me up|pumps me up|psych me up|get me going", {"loud": 1}),
    ("Angry", "angry angrier anger rage raging furious aggressive violent mad hateful|pissed off", {"angry": 1}),
    ("Slow", "slow slower slowly downtempo sluggish|slowed down", {"slow": 1, "calm": .3}),
    ("Fast", "fast faster quick speedy frantic frenetic|fast paced", {"fast": 1}),
    ("Dreamy", "dreamy dreamier dream ethereal hazy floaty floating atmospheric spacey spacy space airy lush shimmering cosmic stars starry", {"dreamy": 1}),
    ("Dark", "dark darker brooding ominous sinister bleak evil menacing gothic", {"dark": 1}),
    ("Moody", "moody pensive introspective contemplative thoughtful reflective emotional", {"sad": .5, "night": .5, "calm": .3}),
    ("Spooky", "spooky creepy eerie haunting haunted halloween scary horror unsettling", {"spooky": 1}),
    ("Romantic", "romantic romance love lovey tender intimate sensual sexy seductive kissing|in love|date night|love song|love songs|slow dance", {"tender": 1}),
    ("For a party", "party parties partying club clubbing|house party|pre game|pregame|night out|going out", {"dance": 1, "loud": .4, "happy": .3}),
    ("To dance to", "dance danceable dancing dancefloor groove groovy groovier rave", {"dance": 1}),
    ("Funky", "funky funkier bassline slap", {"funky": 1}),
    ("Acoustic", "acoustic unplugged campfire fingerpicked fingerpicking|stripped back|stripped down|around a fire", {"acoustic": 1}),
    ("Synths", "synth synths synthy synthesizer synthesizers synthesiser", {"synth": 1}),
    ("Instrumental", "instrumental instrumentals wordless|no vocals|no lyrics|no words|no singing|without vocals|without lyrics|without words|without singing", {"instrumental": 1}),
    ("Piano", "piano pianos keys", {"piano": 1}),
    ("Strings", "strings violin violins cello orchestra orchestral symphonic", {"strings": 1}),
    ("Horns", "horns horn brass trumpet trumpets saxophone sax trombone", {"horns": 1}),
    ("Guitars", "guitar guitars riff riffs|guitar solo|guitar solos", {"guitar": 1}),
    ("Bass", "bass bassy 808 808s|bass heavy|heavy bass", {"bass": 1}),
    ("Drums", "drums drum drumming percussion", {"drums": 1}),
    ("Jazzy", "jazzy", {"jazzy": 1}),
    ("Epic", "epic cinematic grand dramatic majestic battle boss|boss fight|movie", {"epic": 1}),
    ("To study to", "study studying focus focused focusing concentrate concentrating concentration homework coding programming reading writing|in the background|background music|get work done|deep work|at work|working on", {"beats": .8, "calm": .6, "instrumental": .6}),
    ("To sleep to", "sleep sleeping sleepy asleep bedtime lullaby nap napping dozing|fall asleep", {"ambient": 1, "calm": .8, "slow": .4}),
    ("To work out to", "gym workout workouts lifting exercise exercising training running run jog jogging sprint cardio|work out|working out", {"gym": 1, "loud": .5, "fast": .4}),
    ("To drive to", "drive driving highway motorway car cruising roadtrip|road trip|open road|on the road", {"drive": 1, "slow": -.2}),
    ("Late at night", "night nighttime nocturnal midnight|late night|after dark|after hours|at night", {"night": 1}),
    ("In the morning", "morning mornings sunrise dawn breakfast coffee cafe|wake up|waking up|coffee shop", {"bright": .8, "calm": .6, "acoustic": .5}),
    ("Rainy", "rain raining rainy drizzle storm stormy overcast|grey day|gray day", {"sad": .5, "calm": .7, "dreamy": .4}),
    ("Summer", "summer summery sunny sunshine beach barbecue bbq pool surf surfing holiday vacation tropical|good weather", {"summer": 1, "happy": .5}),
    ("Winter", "winter wintry snow snowy cold icy frozen", {"calm": .5, "dreamy": .6, "sad": .3}),
    ("Autumn", "autumn autumnal october november|fall leaves|falling leaves", {"acoustic": .7, "sad": .4, "calm": .4}),
    ("Nostalgic", "nostalgic nostalgia retro vintage throwback throwbacks childhood memories oldies|old school|oldschool", {"retro": 1}),
    ("Trippy", "trippy psychedelic psychedelia acid hallucinating stoned swirling", {"psychedelic": 1}),
    ("Strange", "strange weird weirder odd quirky experimental abstract avantgarde|avant garde|out there", {"weird": 1}),
    ("Heavy", "heavy heavier crushing distorted distortion noisy brutal moshpit mosh headbang|mosh pit", {"heavy": 1}),
    ("Raw", "raw gritty rough dirty scrappy", {"raw": 1}),
    ("Voices together", "choir harmonies harmony|sing along|singalong", {"choir": 1}),
    ("Beats", "beat beats", {"beats": 1}),
    ("Rapped", "rapped rapping bars", {"rapped": 1}),
    ("Screamed", "screaming screamed screams shouting yelling", {"screamed": 1}),
    ("Like a video game", "chiptune chiptunes|8 bit|16 bit|video game|video games|game music", {"chip": 1}),
    ("Catchy", "catchy earworm earworms hooks", {"catchy": 1}),
    ("For dinner", "dinner cooking wine|dinner party", {"jazzy": .5, "calm": .6, "tender": .3}),
    ("For chores", "chores housework cleaning tidying|clean the house|cleaning the house|clean up|clean the kitchen|do the dishes|doing the dishes|tidy up", {"happy": .7, "fast": .5, "dance": .5}),
    ("Beautiful", "beautiful gorgeous pretty lovely", {"dreamy": .6, "tender": .5, "calm": .3}),
]
# Who sings. By what is known of the singers first, and by the sound where nothing is.
VOICES = {"woman": "female woman women girl girls lady ladies|female vocals|female vocal|female singer|female singers|female voice|female voices|female vocalist|female vocalists|women singing|woman singing|girl singing|girls singing|lady singing|woman sings|women sing|girl sings|girls sing|lady sings|she sings|sung by a woman|sung by women|sung by a girl",
          "man": "male man men guy guys|male vocals|male vocal|male singer|male singers|male voice|male voices|male vocalist|male vocalists|men singing|man singing|guy singing|guys singing|man sings|men sing|guy sings|guys sing|he sings|sung by a man|sung by men|sung by a guy"}
VOICE_NAMES = {"woman": "A woman sings", "man": "A man sings"}
# What is asked of plays and hearts.
HEARD = [("new", "New to you", "unheard unplayed|never heard|havent heard|have not heard|never played|havent played|have not played|dont know|new to me|not heard before|deep cuts"),
         ("old", "Not heard for long", "forgotten neglected|havent heard in a while|havent heard in ages|have not heard in a while|havent played in a while|not heard in a while|for a while|long time|used to love|used to play"),
         ("most", "Played a lot", "favorite favorites favourite favourites|most played|play a lot|listen to a lot|on repeat|go to"),
         ("loved", "Loved", "loved hearted liked|i love|with a heart|my loved")]

LANDS = {
    "GB": ("Britain", "british uk britain english england scottish scotland welsh wales|united kingdom|great britain"),
    "US": ("America", "american usa america|united states|the states"),
    "JP": ("Japan", "japanese japan"), "KR": ("Korea", "korean korea"), "CN": ("China", "chinese china"),
    "TW": ("Taiwan", "taiwanese taiwan"), "AU": ("Australia", "australian australia aussie"), "NZ": ("New Zealand", "kiwi|new zealand"),
    "CA": ("Canada", "canadian canada"), "FR": ("France", "french france"), "DE": ("Germany", "german germany"),
    "SE": ("Sweden", "swedish sweden"), "NO": ("Norway", "norwegian norway"), "DK": ("Denmark", "danish denmark"),
    "FI": ("Finland", "finnish finland"), "IS": ("Iceland", "icelandic iceland"), "IE": ("Ireland", "irish ireland"),
    "RU": ("Russia", "russian russia"), "BY": ("Belarus", "belarusian belarus"), "UA": ("Ukraine", "ukrainian ukraine"),
    "PL": ("Poland", "polish poland"), "IT": ("Italy", "italian italy"), "ES": ("Spain", "spanish spain"), "PT": ("Portugal", "portuguese portugal"),
    "GR": ("Greece", "greek greece"), "NL": ("the Netherlands", "dutch netherlands holland"), "BE": ("Belgium", "belgian belgium"),
    "AT": ("Austria", "austrian austria"), "CH": ("Switzerland", "swiss switzerland"), "BR": ("Brazil", "brazilian brazil"),
    "AR": ("Argentina", "argentinian argentine argentina"), "MX": ("Mexico", "mexican mexico"), "CL": ("Chile", "chilean chile"),
    "CO": ("Colombia", "colombian colombia"), "CU": ("Cuba", "cuban cuba"), "JM": ("Jamaica", "jamaican jamaica"), "PR": ("Puerto Rico", "puerto rican|puerto rico"),
    "IN": ("India", "indian india"), "NG": ("Nigeria", "nigerian nigeria"), "ZA": ("South Africa", "south african|south africa"), "TR": ("Turkey", "turkish"),
    "IL": ("Israel", "israeli israel"), "TH": ("Thailand", "thai thailand"), "ID": ("Indonesia", "indonesian indonesia"), "PH": ("the Philippines", "filipino philippines"),
}
REGIONS = {
    "Scandinavia": ("scandinavian scandinavia nordic", "SE NO DK FI IS"),
    "Europe": ("european europe", "GB FR DE SE NO DK FI IS IE RU BY UA PL IT ES PT GR NL BE AT CH"),
    "Asia": ("asian asia", "JP KR CN TW TH ID PH IN"), "Latin America": ("latin latino latina|latin american|south american|south america", "BR AR MX CL CO CU PR"),
    "Africa": ("african africa", "NG ZA"),
}

# Other ways to write a genre, and what the tags call it.
GENRES_TOO = {"hiphop": "hip hop", "rap": "hip hop", "rnb": "r b", "r and b": "r b", "rhythm and blues": "r b", "lofi": "lo fi", "synthpop": "synth pop",
              "dnb": "drum and bass", "drum n bass": "drum and bass", "triphop": "trip hop", "postpunk": "post punk", "postrock": "post rock",
              "alt rock": "alternative rock", "alt": "alternative", "prog": "progressive rock", "prog rock": "progressive rock", "psych rock": "psychedelic rock",
              "edm": "electronic", "electronica": "electronic", "electro pop": "electropop", "chill wave": "chillwave", "vapor wave": "vaporwave",
              "soundtracks": "soundtrack", "ost": "soundtrack", "metal": "metal", "nu metal": "nu metal"}
# Tags that say too little to be what somebody means by the word alone.
MORE_GENRES = """afrobeat|afrobeats|bluegrass|bossa nova|breakcore|bubblegum pop|celtic|chamber pop|chiptune|city pop|classical|cumbia|dancehall|darkwave|death metal
 black metal|thrash metal|doom metal|disco|doo wop|drill|drone|dub|dubstep|drum and bass|eurobeat|flamenco|future funk|garage|gospel|glam rock|goth|gothic rock
 grime|grunge|hyperpop|house|deep house|hardstyle|industrial|j pop|j rock|jungle|k pop|krautrock|latin|mandopop|math rock|metalcore|midwest emo|motown|new age
 noise|opera|phonk|post punk|post rock|progressive rock|punk|reggae|reggaeton|rockabilly|salsa|samba|screamo|ska|slowcore|smooth jazz|soul|surf rock|swing
 synthwave|techno|trance|trap|trip hop|uk garage|vaporwave|witch house|yacht rock|barbershop|mariachi|folk|country|blues|jazz|pop|rock|metal|r b|hip hop"""
NOT_GENRES = {"other", "unknown", "misc", "world", "live", "acoustic", "instrumental", "dance", "ballad", "vocal", "experimental", "orchestral", "psychedelic", "retro", "hardcore"}

LIKE = {"like", "similar", "alike", "la", "resembling", "reminiscent"}
BY = {"by"}
NOT = {"not", "no", "without", "except", "minus", "avoid", "nothing", "never", "less", "dont", "isnt", "arent", "excluding", "skip"}
MORE = {"very", "really", "super", "extremely", "so", "extra", "incredibly", "proper", "insanely", "totally"}
LESS = {"bit", "slightly", "kinda", "kind", "somewhat", "little", "sort", "sorta", "fairly", "touch"}
AND = {"and", "or", "n", "plus", "meets", "x", "with", "vs", "then"}
FILLER = set("""a an the of for to in on at as is are was be been being am im i ive id me my mine we our us you your it its this that these those there here he she they them
 his her their and or but so with from into over under up down out off then than when while where what who how if because about around just only also too very really super
 song songs music track tracks tune tunes playlist mix mixtape list set album albums band bands artist artists singer singers musician vibe vibes vibey vibing mood moods
 feel feels feeling feelings feelin something some stuff thing things anything everything give get got make made play playing put want wanna need would could should
 can will let lets please kind kinda sort type style styled sound sounds sounding sounded like similar alike more most much many lot lots bit little less few good great nice best
 better cool amazing awesome perfect ones one two three four five day days time times moment right now today tonight tomorrow yesterday im ill youre dont do does doing did have has had having no not without
 yes ok okay hey hi maybe perhaps stuff full whole all any every each other another again big small monday tuesday wednesday thursday friday saturday sunday weekend week friends friend family first last headphones background still even ever go going goes come coming home old new recent
 im gonna by listen listening listened hear heard hearing plus meets n x la era sound ish person people world life really hour hours minutes minute min mins song
 sing sings singing sung between during version versions""".split())

NUMBERS = {"a": 1, "an": 1, "one": 1, "two": 2, "three": 3, "four": 4, "five": 5, "six": 6, "ten": 10, "twenty": 20, "thirty": 30, "forty": 40, "fifty": 50}
# "Under" and the like, the longest first; True for shorter.
SHORTER_LONGER = [(tuple(said.split()), shorter) for shorter, all_ in ((True, "no longer than|not longer than|no more than|less than|shorter than|at most|up to|under|below"),
                                                                      (False, "no shorter than|longer than|more than|at least|over|above")) for said in all_.split("|")]
TENS = {"twenties": 20, "thirties": 30, "forties": 40, "fifties": 50, "sixties": 60, "seventies": 70, "eighties": 80, "nineties": 90,
        "noughties": 0, "aughts": 0}


def plain(text):
    """A text as it is compared: small letters without accents."""
    text = unicodedata.normalize("NFKD", str(text or "")).casefold()
    return "".join(c for c in text if not unicodedata.combining(c))


def cut(text):
    """[(word, from, to)]: the words of a text, as plain() has them, and where each stands in it. An apostrophe in a word
    goes ("haven't" is "havent"), and so does "'s" at its end."""
    out = []
    for m in re.finditer(r"[^\W_]+(?:['’‘][^\W_]+)*", text):
        word = m.group()
        word = re.sub(r"['’‘]s$", "", word)
        word = plain(re.sub(r"['’‘]", "", word))
        if word:
            out.append((word, m.start(), m.end()))
    return out


def words_of(name):
    return tuple(w for w, _, _ in cut(name.replace("&", " and ")))


def phrases(said):
    """The ways to write one thing: "one two|three four" are "one", "two" and "three four"."""
    head, *more = said.split("|")
    return [(w,) for w in head.split()] + [tuple(p.split()) for p in more]


def ways(table):
    """{phrase: what it stands for}, for the longest one to be found first."""
    out = {}
    for what, said in table:
        for p in phrases(said):
            out.setdefault(p, what)
    return out


MOOD_WAYS = ways((i, said) for i, (_, said, _) in enumerate(MOODS))
VOICE_WAYS = ways(VOICES.items())
HEARD_WAYS = ways((k, said) for k, _, said in HEARD)
LAND_WAYS = ways([(k, said) for k, (_, said) in LANDS.items()] + [(k, said) for k, (said, _) in REGIONS.items()])
NIGHT = next(i for i, m in enumerate(MOODS) if m[0] == "Late at night")
OLD_BEFORE, NEW_YEARS = 1990, 2          # what "old" means, and how many years back "new" goes
LONGEST = 7                              # words in the longest name or phrase looked for
CLOCK = re.compile(r"(?:1[0-2]|[1-9])(am|pm)$")
DECADE = re.compile(r"(?:(19|20)?(\d)0)s$")
YEAR = re.compile(r"(?:19[2-9]|20[0-4])\d$")


# ---------------------------------------------------------------- what the words ask for

class Names:
    """The names in a library, to be found in what somebody writes. `artists` is {id: {"name", "en"}}, `songs` is
    [(title, artist's name, plays)], `genres` every genre a song has, `common(word)` whether a word is an everyday one."""

    def __init__(self, artists, songs, genres, common=None):
        self.common = common or (lambda word: False)
        self.artists, self.titles, self.genres, self.close = {}, {}, {}, []
        for aid, a in artists.items():
            for name in (a.get("name"), a.get("en")):
                w = words_of(name or "")
                if not w:
                    continue
                for way in (w, w[1:] if w[0] == "the" and len(w) > 1 else w):
                    self.artists.setdefault(way, aid)
                if not name.isascii() and re.search("[\u3040-\u9fff\uac00-\ud7af]", name):
                    self.close.append((plain(name), aid))     # a script without spaces: found inside a longer word too
        for at, (title, artist, plays) in enumerate(songs):
            w = words_of(re.sub(r"\s*[(\[].*", "", title) or title)
            if w and (w not in self.titles or plays > songs[self.titles[w]][2]):
                self.titles[w] = at
        for g in genres:
            w = words_of(g)
            if w and " ".join(w) not in NOT_GENRES:
                self.genres[w] = " ".join(w)
        # Genres nothing here is tagged with are known by their names as well. The model tells what they sound like.
        for g in re.split(r"[|\n]", MORE_GENRES):
            self.genres.setdefault(tuple(g.split()), g.strip())
        for way, tag in GENRES_TOO.items():
            if tuple(tag.split()) in self.genres:
                self.genres[tuple(way.split())] = tag
        # Part of a name does when it can only mean one: "Kendrick", "DOOM".
        whose, whole = {}, {}
        for way, aid in self.artists.items():
            for w in set(way):
                whose.setdefault(w, set()).add(aid)
                whole[w] = max(whole.get(w, 0), len(way))
        self.some = {w: (next(iter(aids)), whole[w]) for w, aids in whose.items() if len(aids) == 1 and len(w) > 3 and w not in FILLER and not self.common(w)
                     and not any((w,) in t for t in (self.artists, self.genres, MOOD_WAYS, VOICE_WAYS, LAND_WAYS))}
        # And where somebody is from, for "from Manchester".
        self.places = {}
        for aid, a in artists.items():
            for place in a.get("places") or ():
                self.places.setdefault(words_of(place), (place, set()))[1].add(aid)


def longest(table, words, at):
    for n in range(min(LONGEST, len(words) - at), 0, -1):
        way = tuple(words[at:at + n])
        if way in table:
            return n, table[way]
    return 0, None


def years_at(words, at, this_year):
    """(how many words, from, to) when years are written here."""
    w, more = words[at], words[at + 1] if at + 1 < len(words) else ""
    def decade(word):
        m = DECADE.match(word)
        if m:
            ten = int(m.group(2)) * 10
            return (int(m.group(1)) * 100 if m.group(1) else 2000 if ten <= 20 else 1900) + ten
        return None if word not in TENS else 1900 + TENS[word] if TENS[word] > 20 else 2000 + TENS[word]
    if w in ("early", "mid", "late", "the") and decade(more) is not None:
        n, d = 2, decade(more)
        return (n, d, d + 3) if w == "early" else (n, d + 3, d + 6) if w == "mid" else (n, d + 6, d + 9) if w == "late" else (n, d, d + 9)
    if decade(w) is not None:
        return 1, decade(w), decade(w) + 9
    if w in ("before", "after", "since", "until", "pre", "post") and (YEAR.match(more) or decade(more) is not None):
        y = int(more) if YEAR.match(more) else decade(more)
        last = y if YEAR.match(more) else y + 9
        return (2, 0, y - 1) if w in ("before", "pre") else (2, 0, last) if w == "until" else (2, last + 1, 9999) if w in ("after", "post") else (2, y, 9999)
    if YEAR.match(w):
        y = int(w)
        if at + 2 < len(words) and more in ("to", "and", "until", "till") and YEAR.match(words[at + 2]):
            return 3, min(y, int(words[at + 2])), max(y, int(words[at + 2]))
        if YEAR.match(more):          # "1994-1998"
            return 2, min(y, int(more)), max(y, int(more))
        return 1, y, y
    if w in ("old", "older"):
        return 1, 0, OLD_BEFORE - 1
    if w in ("new", "newer", "newest", "recent", "latest", "modern"):
        return 1, this_year - NEW_YEARS, 9999
    return 0, 0, 0


def years_said(frm, to, this_year):
    if not frm:
        return "Before %d" % (to + 1)
    if to >= 9999:
        return "Since %d" % frm
    if to == frm:
        return str(frm)
    if to - frm == 9 and frm % 10 == 0:
        return "%ds" % frm
    return "%d to %d" % (frm, to)


def each_at(words, at):
    """(how many words, (from, to) in seconds, what it is called) when it is said here how long each song should be: "under 3
    minutes", "long songs", "short punk songs". More than MINUTES of them are the whole list's."""
    for said, shorter in SHORTER_LONGER:
        k = at + len(said)
        n = int(words[k]) if k < len(words) and words[k].isdigit() and len(words[k]) < 3 else NUMBERS.get(words[k], 0) if k < len(words) else 0
        if tuple(words[at:k]) == said and 0 < n <= MINUTES and words[k + 1:k + 2] and words[k + 1] in ("minute", "minutes", "min", "mins"):
            return len(said) + 2, (1, n * 60) if shorter else (n * 60, 1 << 30), "%s %d minute%s" % ("Under" if shorter else "Over", n, "" if n == 1 else "s")
    if words[at] in ("long", "longer", "short", "shorter") and any(x in ("songs", "tracks", "tunes", "ones") for x in words[at + 1:at + 3]):
        return (1, (330, 1 << 30), "Long songs") if words[at].startswith("long") else (1, (1, 150), "Short songs")
    return 0, None, ""


def length_at(words, at):
    """(how many words, songs, seconds) when it is said here how long the list should be."""
    w, more = words[at], words[at + 1] if at + 1 < len(words) else ""
    if w == "half" and more in ("an", "a") and words[at + 2:at + 3] == ["hour"]:
        return 3, 0, 1800
    if w == "half" and more == "hour":
        return 2, 0, 1800
    n = int(w) if w.isdigit() and len(w) < 4 else NUMBERS.get(w, 0)
    if n and more in ("hour", "hours", "h"):
        return 2, 0, n * 3600
    if n and more in ("minute", "minutes", "min", "mins"):
        return 2, 0, n * 60
    if n > 1 and more in ("songs", "tracks", "tunes"):
        return 2, n, 0
    if n > 4 and more not in ("am", "pm", "bit", "bpm") and any(x in ("songs", "tracks", "tunes") for x in words[at + 2:at + 4]):
        return 1, n, 0               # "20 sad songs"
    return 0, 0, 0


def read(text, names, this_year, off=()):
    """What the words ask for: (parts, names that are not in the library, songs, seconds, the words that describe a sound).
    A part is {"id", "kind", "label", "not", "much", ...}: what else is in it depends on its kind. The ones in `off` are
    given too, and their words are left out of the last."""
    text = text[:MOST_WORDS]
    toks = cut(text)
    words = [w for w, _, _ in toks]
    between = [text[toks[i - 1][2]:toks[i][1]] if i else "" for i in range(len(toks))]       # what stands before each word
    small = text == text.lower()
    parts, missing, used = [], [], [""] * len(words)          # used: "part", "cue" or "name", for the words that are spoken for
    songs = seconds = 0
    liking, last = False, None

    def refused(at):
        """Whether what stands at `at` is something somebody does not want."""
        i, steps = at - 1, 0
        while i >= 0 and steps < 5:
            if re.search(r"[.!?;:,\n]", between[i + 1]):
                return False
            if words[i] == "but" and i and words[i - 1] in ("anything", "everything", "all"):
                return True
            if words[i] == "but" and i and words[i - 1] == "nothing":
                return False
            if words[i] in NOT:
                return True
            if words[i] in AND and last and last["not"] and last["ends"] <= i and all(w in FILLER for w in words[last["ends"]:i]):
                return True
            if words[i] not in FILLER and words[i] not in MORE and words[i] not in LESS and words[i] not in LIKE and words[i] != "too":
                return False
            if words[i] == "but":
                return False
            i, steps = i - 1, steps + 1
        return False

    def how_much(at):
        i, seen = at - 1, []
        while i >= 0 and len(seen) < 3 and not re.search(r"[.!?;:,\n]", between[i + 1]) and (words[i] in MORE or words[i] in LESS or words[i] in ("a", "of", "too")):
            seen.append(words[i])
            i -= 1
        return .6 if any(w in LESS for w in seen) else 1.4 if any(w in MORE for w in seen) else 1

    def add(at, n, kind, key, label, **more):
        nonlocal last
        no = more.pop("no", None)
        no = refused(at) if no is None else no
        part = {"id": "%s:%s%s" % ("-" if no else "", kind, "" if key == "" else ":" + str(key)), "kind": kind, "label": label, "not": no, "at": at, "ends": at + n, **more}
        for i in range(at, at + n):
            used[i] = "name" if kind in ("like", "by") else "part"
        if not any(p["id"] == part["id"] for p in parts):
            parts.append(part)
        last = part

    def named(at):
        """The artist written here, when it is meant as one: (words, id)."""
        n, aid = longest(names.artists, words, at)
        if not n:
            for close, who in names.close:
                if close in words[at]:
                    return 1, who
            who, whole = names.some.get(words[at], (None, 0))
            return (1, who) if who and (liking or whole == 2) else (0, None)
        if n > 1 and not all(w in FILLER for w in words[at:at + n]):
            return n, aid
        w = words[at]
        if n > 1 or w in FILLER:
            return 0, None
        big = lambda i: text[toks[i][1]].isupper()
        # A name by itself, and "Blur and Oasis".
        if len(words) == 1 or at + 2 < len(words) and words[at + 1] in AND and big(at) and big(at + 2):
            return 1, aid
        if liking or not small and text[toks[at][1]].isupper() and between[at] and not re.search(r"[.!?\n]", between[at]):
            return 1, aid
        spoken = (w,) in MOOD_WAYS or (w,) in names.genres or (w,) in LAND_WAYS or (w,) in VOICE_WAYS
        return (0, None) if spoken or names.common(w) else (1, aid)

    at = 0
    while at < len(words):
        w = words[at]
        if re.search(r"[.!?;:\n]", between[at]) or w == "but" or liking and "," not in between[at] and w not in AND and used[at - 1] in ("name", "part"):
            liking = False
        # ---- names
        if w in LIKE and (w != "la" or at and words[at - 1] == "a"):
            liking, used[at] = True, "cue"
            at += 1
            continue
        joined = liking and at and (used[at - 1] == "cue" or "," in between[at] or words[at - 1] in AND or words[at - 1] in ("to", "the", "from", "as"))
        n, aid = named(at)
        if n:
            by = at and words[at - 1] in ("by", "from") and not liking
            add(at, n, "by" if by else "like", aid, None, who=aid)
            liking = not by
            at += n
            continue
        if joined and w not in AND:
            n, song = longest(names.titles, words, at)
            if n and (n > 1 or not (w in FILLER or (w,) in MOOD_WAYS or (w,) in names.genres or (w,) in LAND_WAYS)) and not all(x in FILLER for x in words[at:at + n]):
                more = 0
                if at + n < len(words) and words[at + n] in BY:
                    k, who = longest(names.artists, words, at + n + 1)
                    more = k + 1 if k else 0
                add(at, n + more, "like", "song%d" % song, None, song=song)
                at += n + more
                continue
            # A name after "like" that nobody here has: "like The Smiths".
            first = at + (w == "the")
            end = first
            while end < len(words) and end - first < 4 and (end == at or not re.search(r"[.,!?;:\n&]", between[end])) and words[end] not in AND \
                    and words[end] not in FILLER and not any(longest(t, words, end)[0] for t in (MOOD_WAYS, names.genres, LAND_WAYS, VOICE_WAYS)):
                end += 1
            run = words[first:end]
            big = not small and run and all(text[toks[i][1]].isupper() for i in range(first, end))
            odd = small and run and (not all(names.common(x) for x in run) or first > at and words[at - 1] in AND)
            if big or odd:
                missing.append(text[toks[at][1]:toks[end - 1][2]])
                for i in range(at, end):
                    used[i] = "name"
                at = end
                continue
        if w == "from":
            n, place = longest(names.places, words, at + 1)
            if n and not longest(LAND_WAYS, words, at + 1)[0]:
                add(at + 1, n, "land", plain(place[0]).replace(" ", "-"), place[0], who=sorted(place[1]))
                at += 1 + n
                continue
        # ---- how long, when, how often heard
        n, each, name = each_at(words, at)
        if n:
            add(at, n, "length", "%d-%d" % each, name, each=each)
            at += n
            continue
        n, many, secs = length_at(words, at)
        if n:
            songs, seconds = many or songs, secs or seconds
            used[at:at + n] = ["cue"] * n
            at += n
            continue
        found = [(longest(HEARD_WAYS, words, at), "heard"), (longest(VOICE_WAYS, words, at), "voice"), (longest(MOOD_WAYS, words, at), "mood"),
                 (longest(names.genres, words, at), "genre"), (longest(LAND_WAYS, words, at), "land")]
        n, frm, to = years_at(words, at, this_year)
        found.append(((n, (frm, to)), "years"))
        (n, what), kind = max(found, key=lambda f: f[0][0])
        if n:
            if kind == "heard":
                add(at, n, kind, what, next(label for k, label, _ in HEARD if k == what), what=what, no=what != "new" and refused(at))
            elif kind == "voice":
                add(at, n, kind, what, VOICE_NAMES[what], what=what)
            elif kind == "mood":
                no = MOODS[what][0] != "Instrumental" and refused(at)
                add(at, n, kind, plain(MOODS[what][0]).replace(" ", "-"), MOODS[what][0], mood=what, much=(.6 if at and words[at - 1] in ("too", "that", "so", "very") else 1) if no else how_much(at), no=no)
            elif kind == "genre":
                add(at, n, kind, what.replace(" ", "-"), text[toks[at][1]:toks[at + n - 1][2]], tag=what)
            elif kind == "land":
                add(at, n, kind, plain(what), LANDS[what][0] if what in LANDS else what, lands=[what] if what in LANDS else REGIONS[what][1].split())
            else:
                add(at, n, kind, "%d-%d" % what, years_said(*what, this_year), years=what)
            at += n
            continue
        clock = CLOCK.match(w) or w.isdigit() and 0 < int(w) < 13 and at + 1 < len(words) and words[at + 1] in ("am", "pm")
        if clock:
            n = 1 if CLOCK.match(w) else 2
            add(at, n, "mood", "late-at-night", MOODS[NIGHT][0], mood=NIGHT, much=1)
            at += n
            continue
        at += 1

    # What is left goes to the model as it was written, a clause at a time, without what frames it.
    start = 0
    for i in range(1, len(words) + 1):
        if i < len(words) and not re.search(r"[.,!?;:\n]", between[i]):
            continue
        rest = [k for k in range(start, i) if not used[k] and words[k] not in FILLER and words[k] not in NOT and not words[k].isdigit()]
        if rest:
            runs = [[rest[0]]]
            for k in rest[1:]:
                if any(used[j] == "name" for j in range(runs[-1][-1], k)):
                    runs.append([k])
                else:
                    runs[-1].append(k)
            for run in runs:
                said = text[toks[run[0]][1]:toks[run[-1]][2]]
                parts.append({"id": "%swords:%s" % ("-" if refused(run[0]) else "", "-".join(words[run[0]:run[-1] + 1])), "kind": "words", "label": said,
                              "not": refused(run[0]), "text": said, "at": run[0], "ends": run[-1] + 1})
        start = i
    gone = {i for p in parts if p["id"] in off or p["not"] for i in range(p["at"], p["ends"])}
    if any(p["not"] for p in parts):
        gone |= {i for i, w in enumerate(words) if w in NOT}
    said = " ".join(text[a:b] for i, (_, a, b) in enumerate(toks) if used[i] not in ("name", "cue") and i not in gone)
    return parts, missing, songs, seconds, said


# ---------------------------------------------------------------- the model: words as a place on the map

def pieces(text):
    """A text cut the way the model learnt it (GPT-2's rule): a space goes with the word after it."""
    kind = lambda c: "space" if c.isspace() else {"L": "letter", "N": "number"}.get(unicodedata.category(c)[0], "sign")
    out, i, n = [], 0, len(text)
    while i < n:
        m = re.match(r"'(?:s|t|re|ve|m|ll|d)", text[i:i + 3])
        if m:
            out.append(m.group())
            i += m.end()
            continue
        j = i + 1 if text[i] == " " and i + 1 < n and kind(text[i + 1]) != "space" else i
        k, e = kind(text[j]), j + 1
        while e < n and kind(text[e]) == k:
            e += 1
        if k == "space" and e < n and e - j > 1:
            e -= 1
        out.append(text[i:e])
        i = e
    return out


def letters():
    """The sign the model's lists write each byte as."""
    keep = [*range(33, 127), *range(161, 173), *range(174, 256)]
    out = {b: chr(b) for b in keep}
    for b in range(256):
        out.setdefault(b, chr(256 + len(out) - len(keep)))
    return out


class Model:
    """The word half of CLAP (LAION's music model, a RoBERTa of 12 layers with a projection on top), read from the files
    the one-off vibemodel1 made: vocab.json, merges.txt, words.bin (every number, 16 bits each) and words.json (where in it
    each table is). Tried against the model AudioMuse runs: the same places on the map to the fifth decimal."""

    LAYERS, HEADS = 12, 12

    def __init__(self, folder):
        import numpy as np
        self.np = np
        with open(os.path.join(folder, "vocab.json"), encoding="utf-8") as f:
            self.vocab = json.load(f)
        with open(os.path.join(folder, "merges.txt"), encoding="utf-8") as f:
            pairs = [line.split() for line in f.read().split("\n") if line and not line.startswith("#version")]
        self.rank = {tuple(p): i for i, p in enumerate(pairs)}
        self.letters = letters()
        with open(os.path.join(folder, "words.json"), encoding="utf-8") as f:
            index = json.load(f)
        raw, self.w = np.memmap(os.path.join(folder, "words.bin"), dtype="<f2", mode="r"), {}
        for name, (at, shape) in index.items():
            table = raw[at // 2:at // 2 + int(np.prod(shape))].reshape(shape)
            self.w[name] = table if name in ("words", "places") else np.array(table, dtype=np.float32)

    def ids(self, text):
        out = []
        for piece in pieces(text):
            word = [self.letters[b] for b in piece.encode()]
            while len(word) > 1:
                rank, best = min((self.rank.get(pair, 1 << 30), i) for i, pair in enumerate(zip(word, word[1:])))
                if rank == 1 << 30:
                    break
                one, two, new, i = word[best], word[best + 1], [], 0
                while i < len(word):
                    both = i + 1 < len(word) and word[i] == one and word[i + 1] == two
                    new.append(one + two if both else word[i])
                    i += 2 if both else 1
                word = new
            out += [self.vocab.get(sign, 3) for sign in word]
        return [0] + out[:75] + [2]

    def common(self, word):
        """Whether it is an everyday word: the model's list begins with the ones it saw most."""
        return self.vocab.get("\u0120" + word, 1 << 30) < 20000

    def __call__(self, text):
        np, w, ids = self.np, self.w, self.ids(text)
        n = len(ids)

        def level(x, name):
            x = x - x.mean(-1, keepdims=True)
            return x / np.sqrt((x * x).mean(-1, keepdims=True) + 1e-5) * w[name + ".weight"] + w[name + ".bias"]

        def bend(x):         # GELU, with an erf that is right to the seventh decimal
            a = np.abs(x) / np.float32(2 ** .5)
            t = 1 / (1 + np.float32(.3275911) * a)
            erf = 1 - ((((1.061405429 * t - 1.453152027) * t + 1.421413741) * t - .284496736) * t + .254829592) * t * np.exp(-a * a)
            return x * .5 * (1 + np.sign(x) * erf)

        x = level(w["words"][ids].astype(np.float32) + w["places"][2:2 + n].astype(np.float32) + w["kind"][0], "norm")
        for layer in range(self.LAYERS):
            at = "%d." % layer
            q, k, v = ((x @ w[at + a] + w[at + a + ".bias"]).reshape(n, self.HEADS, -1).transpose(1, 0, 2) for a in "qkv")
            look = q @ k.transpose(0, 2, 1) / np.float32(q.shape[-1] ** .5)
            look = np.exp(look - look.max(-1, keepdims=True))
            look = look / look.sum(-1, keepdims=True)
            x = level(x + (look @ v).transpose(1, 0, 2).reshape(n, -1) @ w[at + "o"] + w[at + "o.bias"], at + "n1")
            x = level(x + bend(x @ w[at + "up"] + w[at + "up.bias"]) @ w[at + "down"] + w[at + "down.bias"], at + "n2")
        x = np.tanh(w["pool.weight"] @ x[0] + w["pool.bias"])
        x = w["p2.weight"] @ np.maximum(w["p0.weight"] @ x + w["p0.bias"], 0) + w["p2.bias"]
        return x / np.linalg.norm(x)


# ---------------------------------------------------------------- what is known of the songs

def fingerprints(connect):
    """{Navidrome's song id: (CLAP, MusiCNN)} from AudioMuse, both as float32 or None. Raises when it can't be read."""
    import numpy as np
    out = {}
    with connect() as con:
        for nd, clap, tone in con.execute("select m.provider_track_id, c.embedding, e.embedding from track_server_map m "
                                          "left join clap_embedding c on c.item_id = m.item_id left join embedding e on e.item_id = m.item_id"):
            both = []
            for raw, size in ((clap, 512), (tone, 200)):
                v = np.frombuffer(bytes(raw), dtype="<f4") if raw else None
                both.append(v if v is not None and v.size == size and np.all(np.isfinite(v)) and np.abs(v).max() < 1e4 else None)
            if both[0] is not None or both[1] is not None:
                out[nd] = tuple(both)
    return out


def voice(track, sings):
    """Who sings a song: "woman", "man", "both" or "" when nobody knows. From the people named as its singers, else from
    the artists it is by. `sings(id)` is what MusicBrainz says of a person: "female", "male" or nothing."""
    singers = {pid for pid, _, role, detail in track["credits"] if role == "Vocals" and "background" not in (detail or "") and "choir" not in (detail or "")}
    for people in (singers, [a for a, _ in track["artists"]]):
        said = {{"female": "woman", "male": "man"}.get((sings(p) or "").lower()) for p in people} - {None}
        if said:
            return "both" if len(said) == 2 else said.pop()
    return ""


def gather(home, tracks, albums, artists, about, heard, log):
    """A build's part: writes songs.npz from its own tables. `about(id)` is MusicBrainz's page of an artist or {}, `heard()`
    the fingerprints. What AudioMuse does not tell this time is kept from the last file: a fingerprint belongs to a song."""
    import numpy as np
    folder = os.path.join(home, "vibe")
    os.makedirs(folder, exist_ok=True)
    try:
        new = heard()
    except Exception as e:
        log("vibe: AudioMuse's fingerprints couldn't be read:", (str(e).strip().splitlines() or [type(e).__name__])[0][:200])
        new = {}
    try:
        facts, old_clap, old_tone = opened_songs(os.path.join(folder, "songs.npz"))
        kept = {r[0]: i for i, r in enumerate(facts["songs"])}
    except (OSError, ValueError, KeyError):
        kept = {}
    rows, who = [], {}
    clap, tone = [], []
    for t in sorted(tracks.values(), key=lambda t: t["key"]):
        if not t.get("nd"):
            continue
        alb = albums.get(t["album"]) or {}
        own = [a for a, _ in t["artists"]] or [a for a, _ in alb.get("artists") or []]
        for a in own:
            who.setdefault(a, None)
        rows.append([t["nd"], t["title"], t["artist"] or alb.get("artist") or "", own, alb.get("nd") or alb.get("key") or "", alb.get("title") or "",
                     alb.get("year") or 0, sorted({plain(g) for g in t["genres"]}), round(t["len"] or 0), int(alb.get("addedTs") or 0),
                     voice(t, lambda p: about(p).get("gender"))])
        one, two = new.get(t["nd"]) or (None, None)
        if t["nd"] in kept:
            one = one if one is not None else old_clap[kept[t["nd"]]]
            two = two if two is not None else old_tone[kept[t["nd"]]]
        clap.append(one if one is not None else np.zeros(512, np.float32))
        tone.append(two if two is not None else np.zeros(200, np.float32))
    voices = {}
    for r in rows:
        if r[3] and r[10]:
            voices.setdefault(r[3][0], []).append(r[10])
    for r in rows:
        said = voices.get(r[3][0], []) if r[3] and not r[10] else []
        most = max(set(said), key=said.count) if said else ""
        if most and said.count(most) >= .8 * len(said):
            r[10] = most
    for a in who:
        page, mine = about(a), artists.get(a) or {}
        places = [(page.get(k) or {}).get("name") for k in ("begin-area", "area")]
        who[a] = {"name": mine.get("name") or page.get("name") or "", "en": mine.get("en") or "", "land": page.get("country") or "", "places": [p for p in dict.fromkeys(places) if p]}
    if not rows:
        log("vibe: no songs to write down, the last ones stay")
        return
    tmp = os.path.join(folder, "songs.tmp.npz")
    facts = np.frombuffer(json.dumps({"v": SONGS_V, "songs": rows, "artists": who}, ensure_ascii=False).encode(), dtype=np.uint8)
    np.savez(tmp, facts=facts, clap=np.stack(clap).astype("<f2"), tone=np.stack(tone).astype("<f2"))
    os.replace(tmp, os.path.join(folder, "songs.npz"))
    log("vibe:", len(rows), "songs,", sum(1 for c in clap if np.any(c)), "of them by their sound")


def opened_songs(path):
    """songs.npz as it was written: (the facts, CLAP, MusiCNN), zeros for a song nobody has listened to."""
    import numpy as np
    with np.load(path, allow_pickle=False) as f:
        facts = json.loads(f["facts"].tobytes())
        if facts.get("v") != SONGS_V:
            raise ValueError("songs.npz is of another version")
        clap, tone = f["clap"].astype(np.float32), f["tone"].astype(np.float32)
    for table in (clap, tone):
        table[~np.isfinite(table).all(1)] = 0         # one song that isn't a number would spoil the average of all
    return facts, clap, tone


class Songs:
    """songs.npz, open. Rows are what gather() writes."""

    def __init__(self, path):
        import numpy as np
        self.np = np
        facts, self.clap, self.tone = opened_songs(path)
        self.rows, self.artists = facts["songs"], facts["artists"]
        self.ids = [r[0] for r in self.rows]
        self.heard = np.abs(self.clap).sum(1) > 0
        # AudioMuse has told all it tells of a song: both fingerprints, or the one there is at all.
        self.told = sum(bool(t.any()) for t in (self.clap, self.tone))
        self.known = np.full(len(self.rows), self.told > 0)
        # A song nobody has listened to yet sounds like the rest of its album, and without that like nothing special.
        for table in (self.clap, self.tone):
            there, by_album = np.abs(table).sum(1) > 0, {}
            self.known &= there | (not there.any())
            for i, r in enumerate(self.rows):
                by_album.setdefault(r[4], []).append(i)
            for own in by_album.values():
                some = [i for i in own if there[i]]
                if some and len(some) < len(own):
                    table[[i for i in own if not there[i]]] = table[some].mean(0)
            still = np.abs(table).sum(1) == 0
            if there.any():
                table[still] = table[there].mean(0)
        self.clap /= np.maximum(np.linalg.norm(self.clap, axis=1, keepdims=True), 1e-9)
        self.close = [self.centred(self.clap), self.centred(self.tone)]
        self.tags = [set(r[7]) for r in self.rows]
        count = {}
        for own in self.tags:
            for g in own:
                count[g] = count.get(g, 0) + 1
        self.often = {g: math.log(len(self.rows) / n) for g, n in count.items()}

    def centred(self, table):
        table = table - table.mean(0)
        return table / self.np.maximum(self.np.linalg.norm(table, axis=1, keepdims=True), 1e-9)


# ---------------------------------------------------------------- the songs that fit

NEUTRAL = ("music", "a song", "a piece of music", "This is a music track", "a recording of a song")
VERSIONS = re.compile(r"\b(live|demo|remix|mix|instrumental|acoustic|session|sessions|rehearsal|karaoke|a cappella|mono|take \d+|alternate|alternative|edit|version|bonus)\b")
SCRAPS = re.compile(r"^\W*(intro|outro|interlude|skit|untitled|prelude|segue|reprise|snippet)\b|\b(interlude|skit|snippet)\W*$")


def standard(np, a):
    return (a - a.mean()) / (a.std() + 1e-9)


def once(row):
    """A song by its artist and its name without what stands in brackets: one of its versions is enough."""
    words = words_of(re.sub(r"(?<=\S)\s*[(\[].*| - .*", "", row[1])) or (plain(row[1]),)
    return (row[3][0] if row[3] else plain(row[2]), " ".join({"pt": "part"}.get(w, w) for w in words))


class Picker:
    """Scores every song by every part. `said(text)` is a text's place on the map."""

    def __init__(self, songs, said, heard):
        self.s, self.said, self.np, self.heard = songs, said, songs.np, heard
        self.neutral = self.np.mean([said(t) for t in NEUTRAL], axis=0)

    def towards(self, texts, away=None):
        """How far each song lies towards these words, and away from those."""
        np = self.np
        to = np.mean([self.said(t) for t in texts], axis=0)
        return standard(np, self.s.clap @ (to - (np.mean([self.said(t) for t in away], axis=0) if away else self.neutral)))

    def sound(self, name):
        return self.towards(*SOUNDS[name])

    def near(self, who):
        """How near each song sounds to these: to all of them together, and to the five it is nearest to. Both
        fingerprints count the same."""
        np, out = self.np, 0
        for table in self.s.close:
            mean = table[who].mean(0)
            out = out + standard(np, table @ (mean / max(1e-9, float(np.linalg.norm(mean)))))
            out = out + standard(np, np.sort(table @ table[who].T, axis=1)[:, -5:].mean(1))
        # What they are tagged with has a say too, the rarer the tag the more.
        tags, often = self.s.tags, self.s.often
        theirs = {}
        for i in who:
            for g in tags[i]:
                theirs[g] = theirs.get(g, 0) + often[g] / len(who)
        alike = np.array([sum(theirs.get(g, 0) for g in own) / max(1, len(own)) ** .5 for own in tags])
        return standard(np, out + 1.5 * standard(np, alike))

    def by(self, aid):
        return [i for i, r in enumerate(self.s.rows) if aid in r[3]]

    def score(self, part):
        """(how well each song fits a part, about -2 to 2, or None; which songs may stay, or None)."""
        np, rows, kind = self.np, self.s.rows, part["kind"]
        n = len(rows)
        if kind == "mood":
            return standard(np, sum(w * self.sound(name) for name, w in MOODS[part["mood"]][2].items())), None
        if kind == "words":
            return self.towards([part["text"]]), None
        if kind == "genre":
            tag = " %s " % part["tag"]
            has = np.array([any(tag in " %s " % " ".join(words_of(g)) for g in own) for own in self.s.tags])
            sound = self.towards([part["label"] + " music", "a " + part["label"] + " song"])
            if part["not"]:
                return np.where(has, 2, .5 * sound), ~has
            part["guess"] = not has.any()
            return (np.where(has, 1.4, -.6) + .35 * sound if has.sum() >= 5 else np.where(has, 2, sound)), None
        if kind == "like":
            own = [part["song"]] if "song" in part else self.by(part["who"])
            if not own:
                return np.zeros(n), None
            near = self.near(own)
            if part["not"]:
                keep = np.ones(n, bool)
                keep[own] = False
                return near, keep
            near[own] += .5
            return near, None
        if kind == "voice":
            knows = {"woman": {"woman": 1.7, "both": .8, "man": -2}, "man": {"man": 1.2, "both": .6, "woman": -2}}[part["what"]]
            sound = self.sound(part["what"])
            other = {"woman": "man", "man": "woman"}[part["what"]]
            fit = np.array([knows.get(r[10], .8 * z) for r, z in zip(rows, sound)])
            return fit, None if part["not"] else np.array([r[10] != other for r in rows])
        if kind == "by":
            keep = np.zeros(n, bool)
            keep[self.by(part["who"])] = True
        elif kind == "land":
            if "who" in part:
                there = set(part["who"])
            else:
                there = {a for a, x in self.s.artists.items() if x["land"] in part["lands"]}
            keep = np.array([bool(r[3]) and r[3][0] in there for r in rows])
        elif kind == "length":
            keep = np.array([part["each"][0] <= r[8] <= part["each"][1] for r in rows])
        elif kind == "years":
            keep = np.array([part["years"][0] <= r[6] <= part["years"][1] and r[6] > 0 for r in rows])
        else:
            plays = np.array([self.heard.get(r[0], (0, 0, 0))[0] for r in rows], float)
            last = np.array([self.heard.get(r[0], (0, 0, 0))[1] for r in rows], float)
            if part["what"] == "most":
                return standard(np, np.log1p(plays)), None if part["not"] else plays > 0
            keep = {"new": plays == 0, "old": (plays > 1) & (last < time.time() - 120 * 86400),
                    "loved": np.array([bool(self.heard.get(r[0], (0, 0, 0))[2]) for r in rows])}[part["what"]]
        return None, ~keep if part["not"] else keep

    def pick(self, parts, said="", count=COUNT, seconds=0, seen=()):
        """([(song, [places in parts it fits])], how many more would fit)."""
        np, rows = self.np, self.s.rows
        n, most, asks = len(rows), 0, False
        keep, fits = np.ones(n, bool), []
        if not parts:
            return [], 0
        likes = [p for p in parts if p["kind"] == "like" and not p["not"]]
        total = np.zeros(n)
        for p in parts:
            z, stays = self.score(p)
            if stays is not None and not p["not"] and not stays.any():
                p["none"], stays = True, None         # nothing here is from there or then: said, and passed over
            if stays is not None:
                # Two countries, two bands, two decades: either will do.
                same = [q for q in parts if q["kind"] == p["kind"] and q["not"] == p["not"] and q is not p]
                if not p["not"] and same and p["kind"] in ("land", "by", "years", "heard"):
                    for q in same:
                        more = self.score(q)[1]
                        stays = stays | more if more is not None else stays
                keep &= stays
            if z is None:
                fits.append(None)
                asks = asks or not p.get("none")
                continue
            asks = True
            much = {"like": 1.2 / max(1, len(likes)) ** .6, "words": .9, "genre": 1.1, "voice": 1.1, "heard": .8}.get(p["kind"], 1) * p.get("much", 1)
            # Capped, so that a song has to fit every part and can't make up for one with another.
            z = np.clip(-z if p["not"] else z, -2.5, 1.8)
            total = total + much * z
            most += much
            fits.append(z)
        if not asks:
            return [], 0
        if said and any(p["kind"] in ("mood", "genre", "words") and not p["not"] for p in parts):
            total = total + .35 * np.clip(self.towards([said]), -2, 1.8)
        # Somebody only talking is no song.
        total = total - .8 * np.maximum(0, self.towards(["a person talking, spoken word, a skit"], ["a song with music and singing", "instrumental music"]) - 1.8)
        asked = {p.get("mood") is not None and MOODS[p["mood"]][0] for p in parts}
        for i, r in enumerate(rows):
            title = plain(r[1])
            if r[8] < SHORT or SCRAPS.search(title):
                total[i] -= 3
            elif VERSIONS.search(title.partition("(")[2] or title.partition(" - ")[2] or title.partition("[")[2]):
                kind = VERSIONS.search(title.partition("(")[2] or title.partition(" - ")[2] or title.partition("[")[2]).group(1)
                if not (kind == "acoustic" and "Acoustic" in asked or kind == "instrumental" and "Instrumental" in asked):
                    total[i] -= .5
        for i in range(n):
            if rows[i][0] in seen:
                keep[i] = False
        order = [int(i) for i in np.argsort(-total) if keep[i]]
        if not order:
            return [], 0
        titles, artists, albums, taken = {once(r) for r in rows if r[0] in seen}, {}, {}, []
        by = any(p["kind"] == "by" and not p["not"] for p in parts)
        named = {p["who"] for p in likes if "who" in p}

        def take(i):
            r = rows[i]
            lead = r[3][0] if r[3] else r[2]
            taken.append(i)
            titles.add(once(r))
            artists[lead], albums[r[4]] = artists.get(lead, 0) + 1, albums.get(r[4], 0) + 1

        # "Like Heat Waves" begins with Heat Waves.
        for p in likes:
            if "song" in p and keep[p["song"]] and p["song"] not in taken:
                take(p["song"])
        # The ones that fit well, two by an artist and by an album. Then more by one artist, then the ones that fit less.
        # What does not fit at all stays out, even when that makes a short list.
        steps = [(.3, 2, 2), (.3, 3, 2), (.1, 3, 2), (.3, 5, 3), (.1, 5, 3), (-.1, 5, 3), (.1, 99, 99), (-.1, 99, 99)] if not by else [(-9, 99, 4), (-9, 99, 99)]
        for floor, one, album in steps:
            for i in order:
                if self.enough(taken, count, seconds) or most and total[i] < floor * most:
                    break
                r = rows[i]
                lead = r[3][0] if r[3] else r[2]
                if i in taken or once(r) in titles or artists.get(lead, 0) >= (max(one, 4) if lead in named else one) or albums.get(r[4], 0) >= album:
                    continue
                take(i)
        fit = [i for i in order if not most or total[i] >= .1 * most]
        out = [(i, [k for k, z in enumerate(fits) if z is not None and z[i] >= .8]) for i in self.flow(taken)]
        return out, max(0, len({once(rows[i]) for i in fit} - titles))

    def enough(self, taken, count, seconds):
        if seconds:
            return sum(self.s.rows[i][8] for i in taken) >= seconds - 90 or len(taken) >= 200
        return len(taken) >= count

    def flow(self, taken):
        """The songs in an order that flows: the best one first, then always the one that sounds nearest to the last, and
        never two by one artist in a row when that can be helped."""
        same = lambda a, b: bool(set(self.s.rows[a][3]) & set(self.s.rows[b][3]))
        left, out = list(taken), []
        while left:
            if not out:
                out.append(left.pop(0))
                continue
            here = out[-1]
            near = {i: float(sum(t[i] @ t[here] for t in self.s.close)) - 9 * same(i, here) for i in left}
            nxt = max(left, key=near.get)
            left.remove(nxt)
            out.append(nxt)
        # What was left for last can be two by one artist: one of them goes where it has other neighbours.
        for k in range(1, len(out)):
            if same(out[k], out[k - 1]):
                one = out.pop(k)
                fits = [j for j in range(1, len(out) + 1) if not same(out[j - 1], one) and (j == len(out) or not same(out[j], one))]
                out.insert(max(fits, key=lambda j: float(sum(t[one] @ t[out[j - 1]] for t in self.s.close))) if fits else k, one)
        return out


# ---------------------------------------------------------------- asked by the desktop app

class Vibe:
    """Everything above, behind GET and POST api/vibe. The model and the songs are read when somebody asks and go again
    after IDLE seconds of quiet."""

    def __init__(self, home, nd_db, log):
        self.folder, self.nd_db, self.log = os.path.join(home, "vibe"), nd_db, log
        self.lock, self.used = threading.Lock(), 0.0
        self.model = self.songs = self.names = None
        self.stamp, self.places, self.staying = None, {}, False

    def why_not(self):
        if not os.path.exists(os.path.join(self.folder, "model", "words.bin")):
            return "The part that understands words isn't on the NAS yet."
        if not os.path.exists(os.path.join(self.folder, "songs.npz")):
            return "Atlas hasn't put the songs together yet. That happens when it next builds the library."
        return ""

    def heard(self):
        """{song id: (plays, last played, loved)} from Navidrome's database, {} when it can't be read."""
        try:
            with closing(opened(self.nd_db)) as con:
                # Milliseconds since Navidrome 0.66, text before.
                rows = con.execute("select item_id, play_count, case typeof(play_date) when 'integer' then play_date / 1000 "
                                   "else cast(strftime('%s', play_date) as integer) end, starred from annotation "
                                   "where item_type = 'media_file'").fetchall()
        except Exception as e:
            self.log("vibe: Navidrome's plays couldn't be read:", type(e).__name__, e)
            return {}
        return {i: (n or 0, when or 0, bool(love)) for i, n, when, love in rows}

    def sounds(self):
        """The songs, read in when there are newer ones. Called with the lock held. The way between two songs (atlas_way.py)
        needs no more than these."""
        self.used = time.time()
        path = os.path.join(self.folder, "songs.npz")
        stamp = os.stat(path).st_mtime_ns
        if self.songs is None or stamp != self.stamp:
            self.songs, self.stamp, self.names = Songs(path), stamp, None
        self.stay()
        return self.songs

    def ready(self):
        """Has everything loaded. Called with the lock held."""
        self.used = time.time()
        if self.model is None:
            t = time.time()
            self.model = Model(os.path.join(self.folder, "model"))
            self.log("vibe: loaded in %.1f s" % (time.time() - t))
            self.stay()
        self.sounds()
        if self.names is None:
            plays = self.heard()
            self.names = Names(self.songs.artists, [(r[1], r[2], plays.get(r[0], (0,))[0]) for r in self.songs.rows],
                               {g for r in self.songs.rows for g in r[7]}, self.model.common)

    def stay(self):
        """What is loaded stays until nobody has asked for a while."""
        if not self.staying:
            self.staying = True
            threading.Thread(target=self.leave, daemon=True).start()

    def leave(self):
        while True:
            time.sleep(30)
            with self.lock:
                if time.time() - self.used > IDLE:
                    self.model = self.songs = self.names = None
                    self.staying = False
                    return

    def warm(self):
        try:
            with self.lock:
                self.ready()
        except Exception as e:
            self.log("vibe: couldn't be loaded:", type(e).__name__, e)

    def place(self, text):
        if text not in self.places:
            if len(self.places) > 2000:
                self.places.clear()
            self.places[text] = self.model(text)
        return self.places[text]

    def view(self):
        why = self.why_not()
        if not why and self.model is None:
            threading.Thread(target=self.warm, daemon=True).start()
        return {"ready": not why, "why": why}

    def post(self, body):
        """(status, answer)."""
        texts = lambda v, most: isinstance(v, list) and len(v) <= most and all(isinstance(x, str) for x in v)
        if not isinstance(body, dict) or not isinstance(body.get("words"), str) or not texts(body.get("off", []), 100) or not texts(body.get("seen", []), 5000) \
                or type(body.get("count", COUNT)) is not int:
            return 400, {"error": "bad request"}
        why = self.why_not()
        if why:
            return 503, {"error": why}
        try:
            with self.lock:
                self.ready()
                return 200, self.answer(body["words"], set(body.get("off", [])), set(body.get("seen", [])), max(1, min(MOST, body.get("count", COUNT))))
        except Exception as e:
            # The words themselves stay out of the log.
            self.log("vibe: an answer failed:", type(e).__name__, e)
            return 503, {"error": "Atlas couldn't work that out. Its log says why."}

    def answer(self, words, off, seen, count):
        parts, missing, songs, seconds, said = read(words, self.names, time.gmtime().tm_year, off)
        on = [p for p in parts if p["id"] not in off]
        heard = self.heard() if any(p["kind"] == "heard" for p in on) else {}
        got, left = Picker(self.songs, self.place, heard).pick(on, said, min(songs, 200) or count, min(seconds, 12 * 3600), seen)
        rows, at = self.songs.rows, {id(p): i for i, p in enumerate(parts)}

        def label(p):
            if "song" in p:
                return rows[p["song"]][1]
            return p["label"] or self.songs.artists[p["who"]]["name"]
        return {"parts": [{"id": p["id"], "kind": p["kind"], "label": label(p), **({"not": True} if p["not"] else {}),
                           **({"off": True} if p["id"] in off else {}), **({"none": True} if p.get("none") else {}),
                           **({"guess": True} if p.get("guess") else {})} for p in parts],
                "missing": missing, "songs": [{"id": rows[i][0], "fits": [at[id(on[k])] for k in fits]} for i, fits in got], "left": left}
