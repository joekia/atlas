'use strict';

// Local fixtures only. The clock and queue are interactive but never produce audio.
const mix = [
  ['Golden Gate Girl','Balu Brigada','portal',198,0,2025],
  ['Weird Fishes/Arpeggi','Radiohead','rainbows',318,0,2007],
  ['Two Thousand and Seventeen','Four Tet',null,252,1,2017,'energy','New Energy'],
  ['All I Need','Radiohead','rainbows',228,0,2007],
  ['Daydreaming','Radiohead','moon',384,2,2016],
  ['Roads','Portishead',null,304,1,1994,'dummy','Dummy'],
  ['Nude','Radiohead','rainbows',255,0,2007],
  ['La femme d’argent','Air',null,427,1,1998,'moon-safari','Moon Safari'],
  ['The Smoke','The Smile',null,220,0,2022,'attention','A Light for Attracting Attention'],
  ['Lotus Flower','Radiohead','limbs',301,1,2011],
  ['Sunset Lover','Petit Biscuit',null,238,1,2015,'biscuit','Petit Biscuit'],
  ['Lover, You Should’ve Come Over','Jeff Buckley',null,404,0,1994,'grace','Grace'],
  ['On Melancholy Hill','Gorillaz',null,234,3,2010,'plastic','Plastic Beach'],
  ['Treefingers','Radiohead','kid',222,2,2000],
  ['A Walk','Tycho',null,317,2,2011,'dive','Dive'],
  ['So We Won’t Forget','Khruangbin',null,298,4,2020,'mordechai','Mordechai'],
  ['Everything In Its Right Place','Radiohead','kid',251,1,2000],
  ['Time Moves Slow','BADBADNOTGOOD & Samuel T. Herring',null,274,4,2016,'iv','IV'],
  ['Space Song','Beach House',null,320,3,2015,'depression','Depression Cherry'],
  ['No Surprises','Radiohead','computer',229,0,1997],
  ['Cherry-coloured Funk','Cocteau Twins',null,192,3,1990,'vegas','Heaven or Las Vegas'],
  ['The National Anthem','Radiohead','kid',351,4,2000],
  ['An Ending (Ascent)','Brian Eno',null,266,2,1983,'apollo','Apollo: Atmospheres and Soundtracks'],
  ['High and Dry','Radiohead','bends',257,0,1995],
].map(([name,artist,art,length,genre,year,sleeve,album]) =>
  ({name,artist,art,length,genre,year,sleeve,album}));

const years=mix.map(t=>t.year);
const firstYear=Math.min(...years),lastYear=Math.max(...years);

// The same sample listening history feeds both projections. Positions stand
// in for the sound map that the web app receives from the library. Tracks on
// one record sit close together, inside broader, overlapping genre families.
const mixHistory = [
  // Plays, horizontal and vertical sound coordinates
  [96, .16,.39], [247,-.15,.28], [142,-.21,-.34], [201,-.24,.33],
  [117,-.42,-.06], [161,-.17,-.09], [192,-.09,.39], [132,.04,-.21],
  [138,-.36,.48], [180,-.05,-.37], [109,.16,-.43], [143,-.32,.71],
  [116,.26,.09], [72,-.27,.09], [174,-.51,-.23], [122,.38,-.47],
  [183,-.26,-.18], [159,.55,-.33], [167,.04,.05], [143,-.42,.32],
  [131,.24,-.12], [133,.45,-.68], [69,-.47,.11], [183,-.21,.54],
];
mix.forEach((t,i)=>{
  const [plays,x,y]=mixHistory[i];
  Object.assign(t,{plays,x,y,minutes:Math.round(plays*t.length/60)});
});

// Reuse a track object across the mix, shelves, history and queue so its heart
// and transport state agree everywhere. Timings and play counts are illustrative.
function release(key, title, year, rows, artist='Radiohead') {
  const songs = rows.map(([name,length]) => mix.find(t => t.art===key && t.name===name) ||
    {name, length, artist, art:key, genre:0, year});
  return {key, title, year, artist, songs};
}
const records = [
  release('rainbows','In Rainbows',2007,[
    ['15 Step',237], ['Bodysnatchers',242], ['Nude',255], ['Weird Fishes/Arpeggi',318],
    ['All I Need',228], ['Faust Arp',129], ['Reckoner',290], ['House of Cards',328],
    ['Jigsaw Falling Into Place',249], ['Videotape',280],
  ]),
  release('kid','Kid A',2000,[
    ['Everything In Its Right Place',251], ['Kid A',284], ['The National Anthem',351],
    ['How to Disappear Completely',356], ['Treefingers',222], ['Optimistic',315],
    ['In Limbo',211], ['Idioteque',309], ['Morning Bell',275], ['Motion Picture Soundtrack',420],
  ]),
  release('computer','OK Computer',1997,[
    ['Airbag',284], ['Paranoid Android',383], ['Subterranean Homesick Alien',267],
    ['Exit Music (For a Film)',264], ['Let Down',299], ['Karma Police',261], ['Fitter Happier',117],
    ['Electioneering',230], ['Climbing Up the Walls',285], ['No Surprises',229], ['Lucky',259], ['The Tourist',324],
  ]),
  release('bends','The Bends',1995,[
    ['Planet Telex',259], ['The Bends',246], ['High and Dry',257], ['Fake Plastic Trees',290],
    ['Bones',189], ['(Nice Dream)',233], ['Just',234], ['My Iron Lung',276], ['Bullet Proof… I Wish I Was',208],
    ['Black Star',247], ['Sulk',222], ['Street Spirit (Fade Out)',252],
  ]),
  release('thief','Hail to the Thief',2003,[
    ['2 + 2 = 5',199], ['Sit Down. Stand Up.',259], ['Sail to the Moon',258], ['Backdrifts',322],
    ['Go to Sleep',201], ['Where I End and You Begin',269], ['We Suck Young Blood',296], ['The Gloaming',212],
    ['There There',323], ['I Will',119], ['A Punchup at a Wedding',297], ['Myxomatosis',232],
    ['Scatterbrain',201], ['A Wolf at the Door',201],
  ]),
  release('limbs','The King of Limbs',2011,[
    ['Bloom',315], ['Morning Mr Magpie',281], ['Little by Little',267], ['Feral',193],
    ['Lotus Flower',301], ['Codex',287], ['Give Up the Ghost',290], ['Separator',320],
  ]),
  release('amnesiac','Amnesiac',2001,[
    ['Packt Like Sardines in a Crushd Tin Box',240], ['Pyramid Song',289], ['Pulk/Pull Revolving Doors',247],
    ['You and Whose Army?',191], ['I Might Be Wrong',293], ['Knives Out',254], ['Morning Bell/Amnesiac',194],
    ['Dollars and Cents',291], ['Hunting Bears',121], ['Like Spinning Plates',237], ['Life in a Glasshouse',274],
  ]),
  release('pablo','Pablo Honey',1993,[
    ['You',209], ['Creep',238], ['How Do You?',132], ['Stop Whispering',325], ['Thinking About You',161],
    ['Anyone Can Play Guitar',218], ['Ripcord',190], ['Vegetable',193], ['Prove Yourself',145],
    ['I Can’t',253], ['Lurgee',188], ['Blow Out',282],
  ]),
  release('moon','A Moon Shaped Pool',2016,[
    ['Burn the Witch',221], ['Daydreaming',384], ['Decks Dark',281], ['Desert Island Disk',225],
    ['Ful Stop',367], ['Glass Eyes',173], ['Identikit',267], ['The Numbers',346], ['Present Tense',307],
    ['Tinker Tailor Soldier Sailor Rich Man Poor Man Beggar Man Thief',304], ['True Love Waits',283],
  ]),
  // A5a uses the original album year. Include the six tracks behind “+6 more”.
  release('portal','Portal (The Otherside)',2025,[
    ['The Portal',60], ['So Cold',201], ['Golden Gate Girl',198], ['Sideways',188], ['Birthday Interlude',77],
    ['Backseat',383], ['Politix',273], ['The Question',197], ['4:25',277], ['Isolation',242],
    ['What Do We Ever Really Know?',233], ['Butterfly Boy',302], ['One Eye',229],
    ['BedHead',303], ['But I Do',128], ['The End.',232],
  ],'Balu Brigada'),
];
const recordsByKey = new Map(records.map(r=>[r.key,r]));
const december = [
  {name:'Lights Burn Dimmer', artist:'Fred again.. & Jamie T', sleeve:'lights', album:'Lights Burn Dimmer', plays:16, format:'24/192', rate:3333, length:260},
  {name:'Down Is the New Up', artist:'Radiohead', sleeve:'rainbows2', album:'In Rainbows Disk 2', plays:8, format:'24/44.1', rate:1629, length:299},
  {name:'Breakfast in America', artist:'Supertramp', sleeve:'super', album:'Breakfast in America', plays:23, format:'16/44.1', rate:1001, length:159},
];
const tracks = [...new Set([...mix,...records.flatMap(r=>r.songs),...december])];
const playlist = {name:'December', art:'portal', folder:'Playlists', removed:false};
const player = {
  track: mix[1], playing: false, seconds: 84, loved: new Set([december[0]]),
  upNext: [...mix.slice(2),mix[0]], history: [], mixGenre: null,
};
function duration(s) {
  return Math.floor(s/60) + ':' + String(Math.floor(s%60)).padStart(2,'0');
}
function listeningTime(list) {
  const minutes = Math.round(list.reduce((time,t) => time+t.length,0) / 60);
  return `${minutes >= 60 ? Math.floor(minutes / 60)+' hr ' : ''}${minutes % 60} min`;
}
function summary(list) {
  return `${list.length} tracks <b>·</b> ${listeningTime(list)}`;
}
function artwork(track) {
  if (track.art) return cover(track.art);
  if (track.sleeve && catalogImage(track.sleeve)) return cover(track.sleeve);
  const i = tracks.indexOf(track);
  return `<span class="placeholder" style="--tone:${(i*23)%360}deg">${icon('music',28)}</span>`;
}
function loveButton(track) {
  const loved = player.loved.has(track);
  return iconButton('love','heart',(loved?'Unlove ':'Love ') + escapeText(track.name),17,
    `data-track="${tracks.indexOf(track)}" aria-pressed="${loved}"`);
}
