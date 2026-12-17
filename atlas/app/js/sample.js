'use strict';
/* Sample library for the Atlas 0.6 prototype.
   Real artists, album titles and years; the covers, plays, listens, wishlist and Doctor problems
   are made up. On the NAS this file is replaced by loaders that read Atlas's own build files and
   Doctor's API, in the same shapes. */
(function () {
  const FAMILIES = [
    ['Hip-hop & rap', '#9B6CF0'], ['R&B & soul', '#D58BB0'], ['Jazz & blues', '#7FE3C9'],
    ['Classical & score', '#D5DAE0'], ['Folk & country', '#C8B68A'], ['Electronic', '#4C9BE0'],
    ['Rock & alt', '#2BC4A5'], ['Pop', '#9CCBF2'], ['Other', '#8A929C'],
  ];
  const HIP = 0, RNB = 1, JAZZ = 2, CLASS = 3, FOLK = 4, ELEC = 5, ROCK = 6, POP = 7, OTHER = 8;

  // [artist, title, year, family, tracks ("a|b|c" or a count), credits [[name, role], ...]]
  const ALBUMS = [
    ['Radiohead', 'OK Computer', 1997, ROCK, 'Airbag|Paranoid Android|Subterranean Homesick Alien|Exit Music (For a Film)|Let Down|Karma Police|Fitter Happier|Electioneering|Climbing Up the Walls|No Surprises|Lucky|The Tourist', [['Nigel Godrich', 'Producer']]],
    ['Radiohead', 'Kid A', 2000, ROCK, 'Everything in Its Right Place|Kid A|The National Anthem|How to Disappear Completely|Treefingers|Optimistic|In Limbo|Idioteque|Morning Bell|Motion Picture Soundtrack', [['Nigel Godrich', 'Producer']]],
    ['Radiohead', 'In Rainbows', 2007, ROCK, '15 Step|Bodysnatchers|Nude|Weird Fishes/Arpeggi|All I Need|Faust Arp|Reckoner|House of Cards|Jigsaw Falling into Place|Videotape', [['Nigel Godrich', 'Producer']]],
    ['Pixies', 'Doolittle', 1989, ROCK, 'Debaser|Tame|Wave of Mutilation|I Bleed|Here Comes Your Man|Dead|Monkey Gone to Heaven|Mr. Grieves|Crackity Jones|La La Love You|No. 13 Baby|There Goes My Gun|Hey|Silver|Gouge Away', [['Gil Norton', 'Producer']]],
    ['Pixies', 'Surfer Rosa', 1988, ROCK, 'Bone Machine|Break My Body|Something Against You|Broken Face|Gigantic|River Euphrates|Where Is My Mind?|Cactus|Tony’s Theme|Oh My Golly!|Vamos|I’m Amazed|Brick Is Red', [['Steve Albini', 'Engineer']]],
    ['Slowdive', 'Souvlaki', 1993, ROCK, 'Alison|Machine Gun|40 Days|Sing|Here She Comes|Souvlaki Space Station|When the Sun Hits|Altogether|Melon Yellow|Dagger', [['Ed Buller', 'Producer'], ['Brian Eno', 'Performer']]],
    ['My Bloody Valentine', 'Loveless', 1991, ROCK, 'Only Shallow|Loomer|Touched|To Here Knows When|When You Sleep|I Only Said|Come in Alone|Sometimes|Blown a Wish|What You Want|Soon', [['Kevin Shields', 'Producer'], ['Alan Moulder', 'Engineer']]],
    ['Cocteau Twins', 'Heaven or Las Vegas', 1990, ROCK, 'Cherry-coloured Funk|Pitch the Baby|Iceblink Luck|Fifty-Fifty Clown|Heaven or Las Vegas|I Wear Your Ring|Fotzepolitic|Wolf in the Breast|Road, River and Rail|Frou-frou Foxes in Midsummer Fires', [['Robin Guthrie', 'Producer']]],
    ['Nirvana', 'Nevermind', 1991, ROCK, 'Smells Like Teen Spirit|In Bloom|Come as You Are|Breed|Lithium|Polly|Territorial Pissings|Drain You|Lounge Act|Stay Away|On a Plain|Something in the Way', [['Butch Vig', 'Producer'], ['Andy Wallace', 'Mixer']]],
    ['Nirvana', 'In Utero', 1993, ROCK, 12, [['Steve Albini', 'Engineer']]],
    ['Talking Heads', 'Remain in Light', 1980, ROCK, 'Born Under Punches (The Heat Goes On)|Crosseyed and Painless|The Great Curve|Once in a Lifetime|Houses in Motion|Seen and Not Seen|Listening Wind|The Overload', [['Brian Eno', 'Producer']]],
    ['Joy Division', 'Unknown Pleasures', 1979, ROCK, 'Disorder|Day of the Lords|Candidate|Insight|New Dawn Fades|She’s Lost Control|Shadowplay|Wilderness|Interzone|I Remember Nothing', [['Martin Hannett', 'Producer']]],
    ['The Strokes', 'Is This It', 2001, ROCK, 'Is This It|The Modern Age|Soma|Barely Legal|Someday|Alone, Together|Last Nite|Hard to Explain|New York City Cops|Trying Your Luck|Take It or Leave It', [['Gordon Raphael', 'Producer']]],
    ['Arcade Fire', 'Funeral', 2004, ROCK, 'Neighborhood #1 (Tunnels)|Neighborhood #2 (Laïka)|Une année sans lumière|Neighborhood #3 (Power Out)|Neighborhood #4 (7 Kettles)|Crown of Love|Wake Up|Haïti|Rebellion (Lies)|In the Backseat', []],
    ['Deftones', 'White Pony', 2000, ROCK, 'Feiticeira|Digital Bath|Elite|Rx Queen|Street Carp|Teenager|Knife Party|Korea|Passenger|Change (In the House of Flies)|Pink Maggit', [['Terry Date', 'Producer']]],
    ['twenty one pilots', 'Blurryface', 2015, ROCK, 'Heavydirtysoul|Stressed Out|Ride|Fairly Local|Tear in My Heart|Lane Boy|The Judge|Doubt|Polarize|We Don’t Believe What’s on TV|Message Man|Hometown|Not Today|Goner', []],
    ['Mitski', 'Be the Cowboy', 2018, ROCK, 14, [['Patrick Hyland', 'Producer']]],
    ['Japanese Breakfast', 'Jubilee', 2021, ROCK, 'Paprika|Be Sweet|Kokomo, IN|Slide Tackle|Posing in Bondage|Savage Good Boy|In Hell|Tactics|Sit|Posing for Cars', [['Craig Hendrix', 'Producer']]],
    ['万能青年旅店', '万能青年旅店', 2010, ROCK, 9, []],
    ['The Smiths', 'The Queen Is Dead', 1986, ROCK, 10, []],

    ['Aphex Twin', 'Selected Ambient Works 85–92', 1992, ELEC, 'Xtal|Tha|Pulsewidth|Ageispolis|I|Green Calx|Heliosphan|We Are the Music Makers|Schottkey 7th Path|Ptolemy|Hedphelym|Delphium|Actium', []],
    ['Boards of Canada', 'Music Has the Right to Children', 1998, ELEC, 17, []],
    ['Burial', 'Untrue', 2007, ELEC, 'Untitled|Archangel|Near Dark|Ghost Hardware|Endorphin|Etched Headplate|In McDonalds|Untrue|Shell of Light|Dog Shelter|Homeless|UK|Raver', []],
    ['Daft Punk', 'Discovery', 2001, ELEC, 'One More Time|Aerodynamic|Digital Love|Harder, Better, Faster, Stronger|Crescendolls|Nightvision|Superheroes|High Life|Something About Us|Voyager|Veridis Quo|Short Circuit|Face to Face|Too Long', [['Thomas Bangalter', 'Producer'], ['Guy-Manuel de Homem-Christo', 'Producer']]],
    ['Daft Punk', 'Random Access Memories', 2013, ELEC, 'Give Life Back to Music|The Game of Love|Giorgio by Moroder|Within|Instant Crush|Lose Yourself to Dance|Touch|Get Lucky|Beyond|Motherboard|Fragments of Time|Doin’ It Right|Contact', [['Thomas Bangalter', 'Producer'], ['Guy-Manuel de Homem-Christo', 'Producer'], ['Pharrell Williams', 'Vocals'], ['Nile Rodgers', 'Performer'], ['Giorgio Moroder', 'Performer'], ['Mick Guzauski', 'Mixer']]],
    ['Massive Attack', 'Mezzanine', 1998, ELEC, 'Angel|Risingson|Teardrop|Inertia Creeps|Exchange|Dissolved Girl|Man Next Door|Black Milk|Mezzanine|Group Four|(Exchange)', [['Neil Davidge', 'Producer']]],
    ['Portishead', 'Dummy', 1994, ELEC, 'Mysterons|Sour Times|Strangers|It Could Be Sweet|Wandering Star|It’s a Fire|Numb|Roads|Pedestal|Biscuit|Glory Box', [['Geoff Barrow', 'Producer'], ['Adrian Utley', 'Producer']]],
    ['Björk', 'Homogenic', 1997, ELEC, 'Hunter|Jóga|Unravel|Bachelorette|All Neon Like|5 Years|Immature|Alarm Call|Pluto|All Is Full of Love', [['Mark Bell', 'Producer']]],
    ['Macintosh Plus', 'Floral Shoppe', 2011, ELEC, 11, []],
    ['Four Tet', 'Rounds', 2003, ELEC, 10, []],
    ['Jamie xx', 'In Colour', 2015, ELEC, 'Gosh|Sleep Sound|SeeSaw|Obvs|Just Saying|Stranger in a Room|Hold Tight|Loud Places|I Know There’s Gonna Be (Good Times)|The Rest Is Noise|Girl', [['Young Thug', 'Vocals'], ['Romy Madley Croft', 'Vocals']]],
    ['Justice', 'Cross', 2007, ELEC, 'Genesis|Let There Be Light|D.A.N.C.E.|Newjack|Phantom|Phantom Pt. II|Valentine|Tthhee Ppaarrttyy|DVNO|Stress|Waters of Nazareth|One Minute to Midnight', []],
    ['Caribou', 'Swim', 2010, ELEC, 9, []],

    ['Kanye West', 'My Beautiful Dark Twisted Fantasy', 2010, HIP, 'Dark Fantasy|Gorgeous|Power|All of the Lights (Interlude)|All of the Lights|Monster|So Appalled|Devil in a New Dress|Runaway|Hell of a Life|Blame Game|Lost in the World|Who Will Survive in America', [['Mike Dean', 'Producer'], ['No I.D.', 'Producer'], ['Jeff Bhasker', 'Producer'], ['RZA', 'Producer'], ['Justin Vernon', 'Vocals']]],
    ['Kanye West', 'The College Dropout', 2004, HIP, 'Intro|We Don’t Care|Graduation Day|All Falls Down|I’ll Fly Away|Spaceship|Jesus Walks|Never Let Me Down|Get Em High|Workout Plan|The New Workout Plan|Slow Jamz|Breathe In Breathe Out|School Spirit Skit 1|School Spirit|School Spirit Skit 2|Lil Jimmy Skit|Two Words|Through the Wire|Family Business|Last Call', []],
    ['Kanye West', 'Yeezus', 2013, HIP, 'On Sight|Black Skinhead|I Am a God|New Slaves|Hold My Liquor|I’m in It|Blood on the Leaves|Guilt Trip|Send It Up|Bound 2', [['Rick Rubin', 'Executive producer'], ['Mike Dean', 'Producer'], ['Thomas Bangalter', 'Producer'], ['Guy-Manuel de Homem-Christo', 'Producer'], ['Justin Vernon', 'Vocals']]],
    ['Kendrick Lamar', 'To Pimp a Butterfly', 2015, HIP, 'Wesley’s Theory|For Free? (Interlude)|King Kunta|Institutionalized|These Walls|u|Alright|For Sale? (Interlude)|Momma|Hood Politics|How Much a Dollar Cost|Complexion (A Zulu Love)|The Blacker the Berry|You Ain’t Gotta Lie (Momma Said)|i|Mortal Man', [['Sounwave', 'Producer'], ['Terrace Martin', 'Producer'], ['Flying Lotus', 'Producer'], ['Thundercat', 'Performer'], ['Kamasi Washington', 'Arranger']]],
    ['Kendrick Lamar', 'good kid, m.A.A.d city', 2012, HIP, 'Sherane a.k.a Master Splinter’s Daughter|Bitch, Don’t Kill My Vibe|Backseat Freestyle|The Art of Peer Pressure|Money Trees|Poetic Justice|Good Kid|m.A.A.d City|Swimming Pools (Drank)|Sing About Me, I’m Dying of Thirst|Real|Compton', [['Sounwave', 'Producer'], ['Dr. Dre', 'Executive producer'], ['Pharrell Williams', 'Producer'], ['Just Blaze', 'Producer']]],
    ['Madvillain', 'Madvillainy', 2004, HIP, 22, [['Madlib', 'Producer']]],
    ['J Dilla', 'Donuts', 2006, HIP, 31, []],
    ['A Tribe Called Quest', 'The Low End Theory', 1991, HIP, 'Excursions|Buggin’ Out|Rap Promoter|Butter|Verses from the Abstract|Show Business|Vibes and Stuff|The Infamous Date Rape|Check the Rhime|Everything Is Fair|Jazz (We’ve Got)|Skypager|What?|Scenario', [['Q-Tip', 'Producer'], ['Ali Shaheed Muhammad', 'Producer'], ['Ron Carter', 'Performer']]],
    ['Outkast', 'Aquemini', 1998, HIP, 16, [['Organized Noize', 'Producer']]],
    ['Tyler, the Creator', 'Igor', 2019, HIP, 'Igor’s Theme|Earfquake|I Think|Exactly What You Run From You End Up Chasing|Running Out of Time|New Magic Wand|A Boy Is a Gun|Puppet|What’s Good|Gone, Gone / Thank You|I Don’t Love You Anymore|Are We Still Friends?', [['Kanye West', 'Vocals']]],
    ['Travis Scott', 'Astroworld', 2018, HIP, 'Stargazing|Carousel|Sicko Mode|R.I.P. Screw|Stop Trying to Be God|No Bystanders|Skeletons|Wake Up|5% Tint|NC-17|Astrothunder|Yosemite|Can’t Say|Who? What!|Butterfly Effect|Houstonfornication|Coffee Bean', [['Mike Dean', 'Producer'], ['Hit-Boy', 'Producer']]],

    ['Frank Ocean', 'Blonde', 2016, RNB, 'Nikes|Ivy|Pink + White|Be Yourself|Solo|Skyline To|Self Control|Good Guy|Nights|Solo (Reprise)|Pretty Sweet|Facebook Story|Close to You|White Ferrari|Seigfried|Godspeed|Futura Free', [['Pharrell Williams', 'Producer']]],
    ['Frank Ocean', 'Channel Orange', 2012, RNB, 'Start|Thinkin Bout You|Fertilizer|Sierra Leone|Sweet Life|Not Just Money|Super Rich Kids|Pilot Jones|Crack Rock|Pyramids|Lost|White|Monks|Bad Religion|Pink Matter|Forrest Gump|End', [['Malay', 'Producer'], ['Om’Mas Keith', 'Producer'], ['Pharrell Williams', 'Producer']]],
    ['D’Angelo', 'Voodoo', 2000, RNB, 'Playa Playa|Devil’s Pie|Left & Right|The Line|Send It On|Chicken Grease|One Mo’Gin|The Root|Spanish Joint|Feel Like Makin’ Love|Greatdayndamornin’/Booty|Untitled (How Does It Feel)|Africa', [['Questlove', 'Producer'], ['Russell Elevado', 'Mixer']]],
    ['SZA', 'Ctrl', 2017, RNB, 'Supermodel|Love Galore|Doves in the Wind|Drew Barrymore|Prom|The Weekend|Go Gina|Garden (Say It Like Dat)|Broken Clocks|Anything|Wavy (Interlude)|Normal Girl|Pretty Little Birds|20 Something', []],
    ['Amy Winehouse', 'Back to Black', 2006, RNB, 'Rehab|You Know I’m No Good|Me & Mr Jones|Just Friends|Back to Black|Love Is a Losing Game|Tears Dry on Their Own|Wake Up Alone|Some Unholy War|He Can Only Hold Her|Addicted', [['Mark Ronson', 'Producer'], ['Salaam Remi', 'Producer']]],
    ['Marvin Gaye', 'What’s Going On', 1971, RNB, 'What’s Going On|What’s Happening Brother|Flyin’ High (In the Friendly Sky)|Save the Children|God Is Love|Mercy Mercy Me (The Ecology)|Right On|Wholy Holy|Inner City Blues (Make Me Wanna Holler)', []],
    ['Beyoncé', 'Lemonade', 2016, RNB, 'Pray You Catch Me|Hold Up|Don’t Hurt Yourself|Sorry|6 Inch|Daddy Lessons|Love Drought|Sandcastles|Forward|Freedom|All Night|Formation', [['Diplo', 'Producer'], ['Jack White', 'Performer'], ['James Blake', 'Performer'], ['Kendrick Lamar', 'Vocals'], ['The Weeknd', 'Vocals']]],

    ['Miles Davis', 'Kind of Blue', 1959, JAZZ, 'So What|Freddie Freeloader|Blue in Green|All Blues|Flamenco Sketches', [['John Coltrane', 'Performer'], ['Bill Evans', 'Performer'], ['Cannonball Adderley', 'Performer']]],
    ['John Coltrane', 'A Love Supreme', 1965, JAZZ, 'Acknowledgement|Resolution|Pursuance|Psalm', [['Bob Thiele', 'Producer'], ['Rudy Van Gelder', 'Engineer'], ['McCoy Tyner', 'Performer']]],
    ['Bill Evans Trio', 'Sunday at the Village Vanguard', 1961, JAZZ, 6, [['Bill Evans', 'Performer']]],
    ['Nina Simone', 'Pastel Blues', 1965, JAZZ, 9, []],
    ['Kamasi Washington', 'The Epic', 2015, JAZZ, 17, [['Thundercat', 'Performer']]],

    ['Hans Zimmer', 'Interstellar', 2014, CLASS, 16, []],
    ['Joe Hisaishi', 'Spirited Away', 2001, CLASS, 21, []],
    ['Max Richter', 'The Blue Notebooks', 2004, CLASS, 'The Blue Notebooks|On the Nature of Daylight|Horizon Variations|Shadow Journal|Iconography|Vladimir’s Blues|Arboretum|Old Song|Written on the Sky|The Trees|Organum', []],
    ['Ólafur Arnalds', 're:member', 2018, CLASS, 12, []],

    ['Bon Iver', 'For Emma, Forever Ago', 2007, FOLK, 'Flume|Lump Sum|Skinny Love|The Wolves (Act I and II)|Blindsided|Creature Fear|Team|For Emma|Re: Stacks', [['Justin Vernon', 'Producer']]],
    ['Fleet Foxes', 'Fleet Foxes', 2008, FOLK, 'Sun It Rises|White Winter Hymnal|Ragged Wood|Tiger Mountain Peasant Song|Quiet Houses|He Doesn’t Know Why|Heard Them Stirring|Your Protector|Meadowlarks|Blue Ridge Mountains|Oliver James', [['Phil Ek', 'Producer']]],
    ['Sufjan Stevens', 'Carrie & Lowell', 2015, FOLK, 'Death with Dignity|Should Have Known Better|All of Me Wants All of You|Drawn to the Blood|Eugene|Fourth of July|The Only Thing|Carrie & Lowell|John My Beloved|No Shade in the Shadow of the Cross|Blue Bucket of Gold', [['Thomas Bartlett', 'Producer']]],
    ['Phoebe Bridgers', 'Punisher', 2020, FOLK, 'DVD Menu|Garden Song|Kyoto|Punisher|Halloween|Chinese Satellite|Moon Song|Savior Complex|ICU|Graceland Too|I Know the End', [['Tony Berg', 'Producer'], ['Ethan Gruska', 'Producer']]],
    ['Johnny Cash', 'American IV: The Man Comes Around', 2002, FOLK, 15, [['Rick Rubin', 'Producer']]],

    ['Lorde', 'Melodrama', 2017, POP, 'Green Light|Sober|Homemade Dynamite|The Louvre|Liability|Hard Feelings/Loveless|Sober II (Melodrama)|Writer in the Dark|Supercut|Liability (Reprise)|Perfect Places', [['Jack Antonoff', 'Producer'], ['Frank Dukes', 'Producer']]],
    ['Charli XCX', 'Brat', 2024, POP, '360|Club Classics|Sympathy Is a Knife|I Might Say Something Stupid|Talk Talk|Von Dutch|Everything Is Romantic|Rewind|So I|Girl, So Confusing|Apple|B2b|Mean Girls|I Think About It All the Time|365', [['A. G. Cook', 'Producer'], ['Finn Keane', 'Producer']]],
    ['Carly Rae Jepsen', 'Emotion', 2015, POP, 'Run Away with Me|Emotion|I Really Like You|Gimmie Love|All That|Boy Problems|Making the Most of the Night|Your Type|Let’s Get Lost|LA Hallucinations|Warm Blood|When I Needed You', [['Ariel Rechtshaid', 'Producer'], ['Dev Hynes', 'Producer']]],
    ['Robyn', 'Body Talk', 2010, POP, 15, [['Klas Åhlund', 'Producer']]],

    ['Buena Vista Social Club', 'Buena Vista Social Club', 1997, OTHER, 14, [['Ry Cooder', 'Producer']]],
    ['Fela Kuti', 'Zombie', 1976, OTHER, 4, []],
  ];

  // Songs you listen to that aren't in the library (they feed Stats and the wishlist).
  const OUTSIDE = [
    ['Radiohead', 'Creep', 'Pablo Honey'], ['Radiohead', 'High and Dry', 'The Bends'], ['Radiohead', 'Fake Plastic Trees', 'The Bends'],
    ['Kanye West', 'Stronger', 'Graduation'], ['Kanye West', 'Heartless', '808s & Heartbreak'], ['Daft Punk', 'Around the World', 'Homework'],
    ['Portishead', 'Machine Gun', 'Third'], ['Massive Attack', 'Unfinished Sympathy', 'Blue Lines'], ['Björk', 'Army of Me', 'Post'],
    ['Lorde', 'Royals', 'Pure Heroine'], ['Kendrick Lamar', 'HUMBLE.', 'DAMN.'], ['Bon Iver', 'Holocene', 'Bon Iver, Bon Iver'],
    ['Frank Ocean', 'Chanel', 'Chanel'], ['Slowdive', 'Sugar for the Pill', 'Slowdive'], ['Burial', 'Kindred', 'Kindred'],
    ['Mitski', 'Nobody', 'Be the Cowboy'], ['Fleet Foxes', 'Helplessness Blues', 'Helplessness Blues'], ['Phoebe Bridgers', 'Motion Sickness', 'Stranger in the Alps'],
  ];

  // What a MusicBrainz release-group search would find (the prototype searches this list).
  const CATALOG = [
    ['Radiohead', 'The Bends', 1995], ['Radiohead', 'Pablo Honey', 1993], ['Radiohead', 'Hail to the Thief', 2003], ['Radiohead', 'A Moon Shaped Pool', 2016], ['Radiohead', 'Amnesiac', 2001],
    ['Kanye West', 'Graduation', 2007], ['Kanye West', '808s & Heartbreak', 2008], ['Kanye West', 'Late Registration', 2005],
    ['Daft Punk', 'Homework', 1997], ['Portishead', 'Third', 2008], ['Portishead', 'Portishead', 1997],
    ['Massive Attack', 'Blue Lines', 1991], ['Massive Attack', 'Protection', 1994], ['Björk', 'Post', 1995], ['Björk', 'Debut', 1993], ['Björk', 'Vespertine', 2001],
    ['Lorde', 'Pure Heroine', 2013], ['Lorde', 'Solar Power', 2021], ['Kendrick Lamar', 'DAMN.', 2017], ['Kendrick Lamar', 'Mr. Morale & the Big Steppers', 2022],
    ['Bon Iver', 'Bon Iver, Bon Iver', 2011], ['Bon Iver', '22, A Million', 2016], ['Frank Ocean', 'Nostalgia, Ultra', 2011],
    ['Pixies', 'Bossanova', 1990], ['Pixies', 'Trompe le Monde', 1991], ['Pixies', 'Doolittle 25', 2014],
    ['Slowdive', 'Just for a Day', 1991], ['Slowdive', 'Pygmalion', 1995], ['Slowdive', 'Slowdive', 2017], ['Slowdive', 'Everything Is Alive', 2023],
    ['My Bloody Valentine', 'm b v', 2013], ['Burial', 'Kindred', 2012, 'ep'], ['Burial', 'Rival Dealer', 2013, 'ep'],
    ['Aphex Twin', 'Selected Ambient Works Volume II', 1994], ['Aphex Twin', 'Richard D. James Album', 1996], ['Aphex Twin', 'Syro', 2014],
    ['Boards of Canada', 'Geogaddi', 2002], ['Boards of Canada', 'Tomorrow’s Harvest', 2013], ['Charli XCX', 'how i’m feeling now', 2020], ['Charli XCX', 'Crash', 2022],
    ['Amy Winehouse', 'Frank', 2003], ['D’Angelo', 'Brown Sugar', 1995], ['D’Angelo and The Vanguard', 'Black Messiah', 2014],
    ['Talking Heads', 'Fear of Music', 1979], ['Talking Heads', 'Speaking in Tongues', 1983], ['Joy Division', 'Closer', 1980],
    ['Mitski', 'Puberty 2', 2016], ['Mitski', 'Laurel Hell', 2022], ['Japanese Breakfast', 'Soft Sounds from Another Planet', 2017],
    ['Phoebe Bridgers', 'Stranger in the Alps', 2017], ['Fleet Foxes', 'Helplessness Blues', 2011], ['Sufjan Stevens', 'Illinois', 2005],
    ['Caribou', 'Our Love', 2014], ['Four Tet', 'There Is Love in You', 2010], ['Kamasi Washington', 'Heaven and Earth', 2018],
    ['Thundercat', 'Drunk', 2017], ['Tyler, the Creator', 'Flower Boy', 2017], ['Tyler, the Creator', 'Call Me If You Get Lost', 2021],
    ['Travis Scott', 'Rodeo', 2015], ['Deftones', 'Around the Fur', 1997], ['Deftones', 'Diamond Eyes', 2010], ['Nirvana', 'Bleach', 1989],
    ['The Strokes', 'Room on Fire', 2003], ['Miles Davis', 'Bitches Brew', 1970], ['John Coltrane', 'Giant Steps', 1960], ['Nina Simone', 'I Put a Spell on You', 1965],
  ];

  const ROLE_FAMILY = { Producer: 'production', 'Executive producer': 'production', Arranger: 'production', Mixer: 'engineering',
    Engineer: 'engineering', Performer: 'performance', Vocals: 'performance' };

  function rng(seed) {
    return function () {
      seed |= 0; seed = seed + 0x6D2B79F5 | 0;
      let t = Math.imul(seed ^ seed >>> 15, 1 | seed);
      t = t + Math.imul(t ^ t >>> 7, 61 | t) ^ t;
      return ((t ^ t >>> 14) >>> 0) / 4294967296;
    };
  }
  const R = rng(20261130);
  const pick = (arr) => arr[Math.floor(R() * arr.length)];
  const gauss = () => { let u = 0, v = 0; while (!u) u = R(); while (!v) v = R(); return Math.sqrt(-2 * Math.log(u)) * Math.cos(2 * Math.PI * v); };
  const slug = (s) => {
    const a = s.normalize('NFKD').replace(/[\u0300-\u036f]/g, '').toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '');
    if (a) return a;
    let h = 2166136261; for (const c of s) { h ^= c.codePointAt(0); h = Math.imul(h, 16777619); }
    return 'u' + (h >>> 0).toString(36);   // names with no Latin letters still get a plain id
  };

  const NOW = Date.UTC(2026, 10, 30, 22, 0) / 1000;
  const DAY = 86400;

  function build() {
    const artists = {}, albums = [], tracks = [], people = {};
    const artistOf = (name, fam) => {
      const id = 'ar-' + slug(name);
      if (!artists[id]) artists[id] = { id, name, fam, albums: [], tracks: 0, plays: 0 };
      return artists[id];
    };
    // galaxy: one region per genre family around a slow spiral, albums as knots inside it
    const famCenter = FAMILIES.map((_, i) => {
      const a = (i / FAMILIES.length) * Math.PI * 2 + 0.4;
      const r = 0.48 + (i % 3) * 0.12;
      return [Math.cos(a) * r, (i % 2 ? 0.18 : -0.12) + gauss() * 0.06, Math.sin(a) * r];
    });
    ALBUMS.forEach((row, ai) => {
      const [artist, title, year, fam, tr, credits] = row;
      const ar = artistOf(artist, fam);
      const key = 'a' + (ai + 1);
      const titles = typeof tr === 'string' ? tr.split('|') : Array.from({ length: tr }, (_, i) => 'Track ' + (i + 1));
      const pop = Math.pow(R(), 1.6) * 1 + 0.15;
      const c = famCenter[fam];
      const knot = [c[0] + gauss() * 0.16, c[1] + gauss() * 0.14, c[2] + gauss() * 0.16];
      const album = { key, n: ai + 1, title, artist, artistId: ar.id, year, fam, tracks: [], plays: 0,
        added: NOW - Math.floor(Math.pow(R(), 1.3) * 1400) * DAY, credits: credits.map(([n, r]) => [n, r]),
        len: 0, format: R() > 0.35 ? 'FLAC 16/44.1' : (R() > 0.5 ? 'FLAC 24/96' : 'FLAC 24/48') };
      titles.forEach((t, i) => {
        const k = 't' + (tracks.length + 1);
        const plays = Math.round(Math.pow(R(), 2.2) * 60 * pop);
        const len = Math.round(150 + R() * 230 + (fam === JAZZ || fam === CLASS ? R() * 300 : 0));
        tracks.push({ key: k, title: t, album: key, artistId: ar.id, artist, n: i + 1, len, fam, plays,
          bpm: Math.round(70 + R() * 90), year,
          g: [knot[0] + gauss() * 0.07, knot[1] + gauss() * 0.06, knot[2] + gauss() * 0.07] });
        album.tracks.push(k);
        album.plays += plays;
        album.len += len;
      });
      ar.albums.push(key);
      ar.tracks += titles.length;
      ar.plays += album.plays;
      albums.push(album);
      for (const [name, role] of credits) {
        const id = 'pe-' + slug(name);
        const p = people[id] || (people[id] = { id, name, roles: {}, albums: [], tracks: 0, artists: {} });
        p.roles[role] = (p.roles[role] || 0) + titles.length;
        if (!p.albums.includes(key)) p.albums.push(key);
        p.tracks += titles.length;
        p.artists[ar.id] = (p.artists[ar.id] || 0) + titles.length;
      }
    });
    // People who are also artists in the library keep one identity.
    for (const p of Object.values(people)) {
      const twin = artists['ar-' + slug(p.name)];
      if (twin) p.artistId = twin.id;
      p.topRole = Object.entries(p.roles).sort((a, b) => b[1] - a[1])[0][0];
      p.family = ROLE_FAMILY[p.topRole] || 'production';
    }

    // Listening history: about three and a half years of listens, most of them in the library.
    const weights = tracks.map((t) => t.plays + 1.5);
    const cum = []; weights.reduce((s, w, i) => (cum[i] = s + w), 0);
    const total = cum[cum.length - 1];
    const pickTrack = () => { const x = R() * total; let lo = 0, hi = cum.length - 1; while (lo < hi) { const m = (lo + hi) >> 1; if (cum[m] < x) lo = m + 1; else hi = m; } return lo; };
    const outside = OUTSIDE.map(([artist, title, album]) => ({ title, artist, album }));
    const ts = [], ti = [], to = [];
    const start = Date.UTC(2023, 2, 4) / 1000;
    const hourW = [3, 2, 1, .6, .3, .2, .3, .8, 1.6, 2, 2.2, 2.4, 3, 2.8, 2.4, 2.4, 2.6, 3, 3.4, 3.8, 4.2, 4.8, 5.2, 4.6];
    const hsum = hourW.reduce((a, b) => a + b, 0);
    const pickHour = () => { let x = R() * hsum; for (let h = 0; h < 24; h++) { x -= hourW[h]; if (x <= 0) return h; } return 23; };
    for (let d = start; d < NOW; d += DAY) {
      const date = new Date(d * 1000);
      const season = 1 + 0.35 * Math.sin((date.getUTCMonth() / 12) * Math.PI * 2 + 1.2);
      const weekend = date.getUTCDay() === 0 || date.getUTCDay() === 6 ? 1.35 : 1;
      const growth = 0.7 + 0.6 * ((d - start) / (NOW - start));
      const quiet = R() < 0.07 ? 0 : 1;
      const n = Math.round(quiet * Math.max(0, (14 + gauss() * 7) * season * weekend * growth));
      for (let k = 0; k < n; k++) {
        const t = d + pickHour() * 3600 + Math.floor(R() * 3600);
        if (t > NOW) continue;
        ts.push(t);
        let k = pickTrack(), tries = 0;
        while (albums[+tracks[k].album.slice(1) - 1].added > t && tries++ < 14) k = pickTrack();
        if (R() < 0.065 || albums[+tracks[k].album.slice(1) - 1].added > t) { ti.push(-1); to.push(Math.floor(R() * outside.length)); }
        else { ti.push(k); to.push(-1); }
      }
    }

    // Wishlist: what you added, and top songs you're missing.
    const ago = (days) => new Date((NOW - days * DAY) * 1000).toISOString();
    const wants = [
      { id: 'w1', kind: 'album', artist: 'Radiohead', title: 'The Bends', year: '1995', source: 'discography', added: ago(2), status: 'wanted' },
      { id: 'w2', kind: 'album', artist: 'Portishead', title: 'Third', year: '2008', source: 'discography', added: ago(4), status: 'wanted' },
      { id: 'w3', kind: 'song', artist: 'Massive Attack', title: 'Unfinished Sympathy', album: 'Blue Lines', source: 'stats', added: ago(6), status: 'wanted' },
      { id: 'w4', kind: 'album', artist: 'Björk', title: 'Vespertine', year: '2001', source: 'manual', added: ago(9), status: 'wanted' },
      { id: 'w5', kind: 'album', artist: 'Pixies', title: 'Doolittle', why: 'replace', ref: 'a4', source: 'doctor', note: 'Clean copy: Skips or cuts out; track 4 skips at 2:10', added: ago(11), status: 'wanted' },
      { id: 'w6', kind: 'album', artist: 'Kendrick Lamar', title: 'DAMN.', year: '2017', source: 'top-songs', added: ago(15), status: 'wanted' },
    ];
    const topMissing = OUTSIDE.map(([artist, title, album], i) => ({ rank: 1 + (i % 5), artist, title, album, artistId: artists['ar-' + slug(artist)] ? 'ar-' + slug(artist) : null }));

    return { FAMILIES, ROLE_FAMILY, albums, tracks, artists: Object.values(artists), people: Object.values(people),
      listens: { ts, ti, to, outside, user: 'joey' }, wants, topMissing, catalog: CATALOG, now: NOW, rng: R };
  }

  const S = build();

  // Doctor: the problems the nightly check and Joey's reports found in the sample library.
  const byTitle = (t) => S.albums.find((a) => a.title === t);
  const trackOf = (a, n) => S.tracks.find((t) => t.key === a.tracks[n - 1]);
  const A = (t) => byTitle(t).key;
  S.doctor = {
    version: '2.3',
    run: { finished: S.now - 6.5 * 3600, took: 1122, files: S.tracks.length, checked: 212, next: '04:30', nd: '' },
    damaged: [
      { album: A('Doolittle'), track: 4, kind: 'bad', detail: 'Skips 0.4 s of audio at 2:10' },
      { album: A('Doolittle'), track: 11, kind: 'bad', detail: 'Skips 1.1 s of audio at 0:47 and 2 more spots' },
      { album: A('Untrue'), track: 6, kind: 'bad', detail: 'Cut off at 3:01 of 5:12' },
      { album: A('Selected Ambient Works 85–92'), track: 9, kind: 'short', detail: 'Plays 4:58 of 5:07' },
      { album: A('Voodoo'), track: 12, kind: 'bad', detail: 'Skips 0.2 s of audio at 4:31' },
      { album: A('Voodoo'), track: 13, kind: 'short', detail: 'Plays 3:40 of 3:52' },
      { album: A('Heaven or Las Vegas'), track: 2, kind: 'bad', detail: 'Cuts out 2.4 s before the end' },
      { album: A('Kind of Blue'), track: 5, kind: 'short', detail: 'Plays 9:01 of 9:26' },
      { album: A('Mezzanine'), track: 3, kind: 'bad', detail: 'No audio could be decoded' },
    ],
    dupes: [
      { key: 'g1', why: ['Same release group'], albums: [{ album: A('Doolittle'), folder: '(1989) Doolittle', tracks: 15, quality: 'FLAC 16/44.1', size: '312 MB', keep: true }, { album: null, title: 'Doolittle 25', folder: '(2014) Doolittle 25', tracks: 50, quality: 'FLAC 16/44.1', size: '1.1 GB' }] },
      { key: 'g2', why: ['Same artist + title'], albums: [{ album: A('Discovery'), folder: '(2001) Discovery', tracks: 14, quality: 'FLAC 24/96', size: '1.4 GB', keep: true }, { album: null, title: 'Discovery', folder: '(2001) Discovery [WEB]', tracks: 14, quality: 'FLAC 16/44.1', size: '402 MB' }] },
      { key: 'g3', why: ['Same release group', 'Same folder'], albums: [{ album: A('Kind of Blue'), folder: '(1959) Kind of Blue', tracks: 5, quality: 'FLAC 24/96', size: '1.0 GB', keep: true }, { album: null, title: 'Kind of Blue (Legacy Edition)', folder: '(1959) Kind of Blue', tracks: 12, quality: 'FLAC 16/44.1', size: '540 MB' }] },
    ],
    trackDupes: [
      { title: 'Runaway', artist: 'Kanye West', items: [['My Beautiful Dark Twisted Fantasy', '58 MB'], ['Runaway (single)', '55 MB']] },
      { title: 'Teardrop', artist: 'Massive Attack', items: [['Mezzanine', '41 MB'], ['Teardrop (single)', '39 MB']] },
    ],
    incomplete: [
      { album: A('Donuts'), have: 27, of: 31, missing: ['Track 6', 'Track 14', 'Track 22', 'Track 30'] },
      { album: A('Madvillainy'), have: 21, of: 22, missing: ['Track 17'] },
      { album: A('Interstellar'), have: 14, of: 16, missing: ['Track 15', 'Track 16'] },
      { album: A('The College Dropout'), have: 20, of: 21, missing: ['Lil Jimmy Skit'] },
    ],
    missing: [
      { title: 'Track 3', artist: 'Four Tet', album: 'Rounds', path: 'Four Tet/(2003) Rounds/03 Track 3.flac' },
      { title: 'Track 8', artist: 'Caribou', album: 'Swim', path: 'Caribou/(2010) Swim/08 Track 8.flac' },
    ],
    nocover: [A('Floral Shoppe'), A('万能青年旅店'), A('Zombie')],
    orphans: [
      { path: 'Burial/(2012) Kindred', files: 3, size: '118 MB', kind: 'folder' },
      { path: 'Slowdive/(1991) Just for a Day', files: 9, size: '402 MB', kind: 'folder' },
      { path: 'Radiohead/(2007) In Rainbows/11 Down Is the New Up.flac', size: '38 MB', kind: 'stray' },
    ],
    leftovers: [{ path: 'Pixies/(1988) Come On Pilgrim', files: ['cover.jpg', 'folder.jpg'] }],
    navidrome: { status: 'In sync.', last: '05:12', pending: 0, ghosts: [
      { id: 'n1', artist: 'Four Tet', title: 'Track 3', album: 'Rounds', path: 'Four Tet/(2003) Rounds/03 Track 3.flac', since: '2026-11-21' },
      { id: 'n2', artist: 'Caribou', title: 'Track 8', album: 'Swim', path: 'Caribou/(2010) Swim/08 Track 8.flac', since: '2026-11-21' },
      { id: 'n3', artist: 'Pixies', title: 'Gigantic', album: 'Surfer Rosa', path: 'Pixies/Surfer Rosa/05 Gigantic.flac', since: '2026-11-02' },
      { id: 'n4', artist: 'Lorde', title: 'Green Light', album: 'Melodrama', path: 'Lorde/Melodrama (Deluxe)/01 Green Light.flac', since: '2026-10-30' },
      { id: 'n5', artist: 'Lorde', title: 'Sober', album: 'Melodrama', path: 'Lorde/Melodrama (Deluxe)/02 Sober.flac', since: '2026-10-30' },
    ] },
    trash: [{ name: '2026-11-30_124057 download Sneaky Bad', size: '96 MB' }, { name: '2026-11-21_090212 cover Four Tet - Rounds', size: '1.2 MB' }],
    backlog: [
      { id: 1, album: A('Doolittle'), kinds: ['decode'], note: 'Track 4 skips at 2:10', created: S.now - 3 * DAY, from: 'atlas' },
      { id: 2, album: A('Melodrama'), kinds: ['split'], note: 'Shows as two albums in Navidrome', created: S.now - 6 * DAY, from: 'doctor' },
      { id: 3, album: A('Body Talk'), kinds: ['badcover', 'titles'], note: 'Wrong cover, and the bonus tracks have the wrong album name', created: S.now - 12 * DAY, from: 'atlas' },
    ],
    fixed: [{ album: A('Souvlaki'), kinds: ['cover'], fixed: S.now - 2 * DAY }],
    intake: {
      status: 'Watching for new downloads from slskd.', files: 1874,
      held: [{ id: 'h1', name: 'Slowdive - Just for a Day (2005)', artist: 'Slowdive', album: 'Just for a Day', bad: 2, total: 9, when: S.now - 5 * 3600, from: 'slskd',
        files: [['03 Catch the Breeze.flac', 'Audio doesn’t match the checksum stored in the file'], ['07 Waves.flac', 'Skips 0.8 s of audio at 1:12']] }],
      passed: [
        { name: 'Doolittle 25', total: 50, to: 'Review', when: S.now - 26 * 3600 },
        { name: 'Pygmalion', total: 9, to: 'Review', when: S.now - 2 * DAY },
        { name: 'Blue Lines', total: 9, to: 'Review', when: S.now - 3 * DAY },
        { name: 'Geogaddi', total: 23, to: 'Review', when: S.now - 4 * DAY },
      ],
      stuck: [{ name: '[1994] Ambient Works', artist: 'Aphex Twin', album: 'Selected Ambient Works Volume II', songs: 18, of: 24, size: '612 MB', changed: S.now - 20 * 3600, settled: true }],
    },
  };
  S.doctor.problemFiles = S.doctor.damaged.map((d, i) => Object.assign({ id: 'f' + (i + 1), title: trackOf(S.albums.find((a) => a.key === d.album), d.track).title }, d));
  window.SAMPLE = S;
})();
