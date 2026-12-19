'use strict';

// Compact, offline copy of the home reference from atlas/app/js/sample.js.
// Each row keeps the final playsOf counts from lab.js so there's no need to
// distribute 19,211 synthetic listens. Keep the seed and draw order unchanged.
function homeSample() {
  const families=[["Hip-hop & rap","#9B6CF0"],["R&B & soul","#D58BB0"],["Jazz & blues","#7FE3C9"],["Classical & score","#D5DAE0"],["Folk & country","#C8B68A"],["Electronic","#4C9BE0"],["Rock & alt","#2BC4A5"],["Pop","#9CCBF2"],["Other","#8A929C"]];
  // Artist, album, year, family, titles (or track count), plays by track.
  const releases=[
    ["Radiohead","OK Computer",1997,6,"Airbag|Paranoid Android|Subterranean Homesick Alien|Exit Music (For a Film)|Let Down|Karma Police|Fitter Happier|Electioneering|Climbing Up the Walls|No Surprises|Lucky|The Tourist",[44,41,30,5,12,71,40,69,71,33,36,60]],
    ["Radiohead","Kid A",2000,6,"Everything in Its Right Place|Kid A|The National Anthem|How to Disappear Completely|Treefingers|Optimistic|In Limbo|Idioteque|Morning Bell|Motion Picture Soundtrack",[4,16,40,16,25,11,16,59,3,57]],
    ["Radiohead","In Rainbows",2007,6,"15 Step|Bodysnatchers|Nude|Weird Fishes/Arpeggi|All I Need|Faust Arp|Reckoner|House of Cards|Jigsaw Falling into Place|Videotape",[5,35,4,9,17,19,14,5,1,6]],
    ["Pixies","Doolittle",1989,6,"Debaser|Tame|Wave of Mutilation|I Bleed|Here Comes Your Man|Dead|Monkey Gone to Heaven|Mr. Grieves|Crackity Jones|La La Love You|No. 13 Baby|There Goes My Gun|Hey|Silver|Gouge Away",[4,8,3,1,6,2,6,1,0,4,5,4,1,0,5]],
    ["Pixies","Surfer Rosa",1988,6,"Bone Machine|Break My Body|Something Against You|Broken Face|Gigantic|River Euphrates|Where Is My Mind?|Cactus|Tony’s Theme|Oh My Golly!|Vamos|I’m Amazed|Brick Is Red",[60,128,46,78,38,115,35,158,25,37,5,3,5]],
    ["Slowdive","Souvlaki",1993,6,"Alison|Machine Gun|40 Days|Sing|Here She Comes|Souvlaki Space Station|When the Sun Hits|Altogether|Melon Yellow|Dagger",[65,81,1,4,21,60,73,2,51,7]],
    ["My Bloody Valentine","Loveless",1991,6,"Only Shallow|Loomer|Touched|To Here Knows When|When You Sleep|I Only Said|Come in Alone|Sometimes|Blown a Wish|What You Want|Soon",[9,9,5,2,11,15,14,14,10,6,1]],
    ["Cocteau Twins","Heaven or Las Vegas",1990,6,"Cherry-coloured Funk|Pitch the Baby|Iceblink Luck|Fifty-Fifty Clown|Heaven or Las Vegas|I Wear Your Ring|Fotzepolitic|Wolf in the Breast|Road, River and Rail|Frou-frou Foxes in Midsummer Fires",[63,227,62,8,89,31,91,18,157,9]],
    ["Nirvana","Nevermind",1991,6,"Smells Like Teen Spirit|In Bloom|Come as You Are|Breed|Lithium|Polly|Territorial Pissings|Drain You|Lounge Act|Stay Away|On a Plain|Something in the Way",[46,7,14,10,6,26,10,21,6,39,30,29]],
    ["Nirvana","In Utero",1993,6,12,[65,1,57,19,48,11,108,71,14,28,26,103]],
    ["Talking Heads","Remain in Light",1980,6,"Born Under Punches (The Heat Goes On)|Crosseyed and Painless|The Great Curve|Once in a Lifetime|Houses in Motion|Seen and Not Seen|Listening Wind|The Overload",[1,0,3,6,2,7,11,1]],
    ["Joy Division","Unknown Pleasures",1979,6,"Disorder|Day of the Lords|Candidate|Insight|New Dawn Fades|She’s Lost Control|Shadowplay|Wilderness|Interzone|I Remember Nothing",[38,44,79,1,38,30,67,27,11,70]],
    ["The Strokes","Is This It",2001,6,"Is This It|The Modern Age|Soma|Barely Legal|Someday|Alone, Together|Last Nite|Hard to Explain|New York City Cops|Trying Your Luck|Take It or Leave It",[1,1,6,3,3,3,6,10,7,0,0]],
    ["Arcade Fire","Funeral",2004,6,"Neighborhood #1 (Tunnels)|Neighborhood #2 (Laïka)|Une année sans lumière|Neighborhood #3 (Power Out)|Neighborhood #4 (7 Kettles)|Crown of Love|Wake Up|Haïti|Rebellion (Lies)|In the Backseat",[4,6,1,1,16,3,2,10,15,7]],
    ["Deftones","White Pony",2000,6,"Feiticeira|Digital Bath|Elite|Rx Queen|Street Carp|Teenager|Knife Party|Korea|Passenger|Change (In the House of Flies)|Pink Maggit",[1,7,56,36,53,80,68,1,8,8,34]],
    ["twenty one pilots","Blurryface",2015,6,"Heavydirtysoul|Stressed Out|Ride|Fairly Local|Tear in My Heart|Lane Boy|The Judge|Doubt|Polarize|We Don’t Believe What’s on TV|Message Man|Hometown|Not Today|Goner",[3,26,18,12,9,26,47,8,15,14,13,21,3,30]],
    ["Mitski","Be the Cowboy",2018,6,14,[13,20,8,23,62,27,61,9,23,26,41,13,12,56]],
    ["Japanese Breakfast","Jubilee",2021,6,"Paprika|Be Sweet|Kokomo, IN|Slide Tackle|Posing in Bondage|Savage Good Boy|In Hell|Tactics|Sit|Posing for Cars",[24,20,98,81,9,23,2,40,81,3]],
    ["万能青年旅店","万能青年旅店",2010,6,9,[31,33,53,5,29,15,51,43,11]],
    ["The Smiths","The Queen Is Dead",1986,6,10,[1,5,24,2,9,9,4,19,19,3]],
    ["Aphex Twin","Selected Ambient Works 85–92",1992,5,"Xtal|Tha|Pulsewidth|Ageispolis|I|Green Calx|Heliosphan|We Are the Music Makers|Schottkey 7th Path|Ptolemy|Hedphelym|Delphium|Actium",[26,34,4,43,10,5,1,5,22,26,20,15,20]],
    ["Boards of Canada","Music Has the Right to Children",1998,5,17,[1,3,7,0,1,9,4,1,10,4,1,3,1,1,6,1,5]],
    ["Burial","Untrue",2007,5,"Untitled|Archangel|Near Dark|Ghost Hardware|Endorphin|Etched Headplate|In McDonalds|Untrue|Shell of Light|Dog Shelter|Homeless|UK|Raver",[23,10,14,19,18,8,3,10,20,2,23,24,6]],
    ["Daft Punk","Discovery",2001,5,"One More Time|Aerodynamic|Digital Love|Harder, Better, Faster, Stronger|Crescendolls|Nightvision|Superheroes|High Life|Something About Us|Voyager|Veridis Quo|Short Circuit|Face to Face|Too Long",[33,91,31,3,42,132,27,6,61,19,15,14,104,19]],
    ["Daft Punk","Random Access Memories",2013,5,"Give Life Back to Music|The Game of Love|Giorgio by Moroder|Within|Instant Crush|Lose Yourself to Dance|Touch|Get Lucky|Beyond|Motherboard|Fragments of Time|Doin’ It Right|Contact",[21,25,3,28,29,36,23,3,39,1,23,36,38]],
    ["Massive Attack","Mezzanine",1998,5,"Angel|Risingson|Teardrop|Inertia Creeps|Exchange|Dissolved Girl|Man Next Door|Black Milk|Mezzanine|Group Four|(Exchange)",[5,12,0,11,8,1,14,13,0,23,0]],
    ["Portishead","Dummy",1994,5,"Mysterons|Sour Times|Strangers|It Could Be Sweet|Wandering Star|It’s a Fire|Numb|Roads|Pedestal|Biscuit|Glory Box",[1,6,1,1,1,1,9,6,3,0,9]],
    ["Björk","Homogenic",1997,5,"Hunter|Jóga|Unravel|Bachelorette|All Neon Like|5 Years|Immature|Alarm Call|Pluto|All Is Full of Love",[19,33,25,2,56,13,11,58,9,46]],
    ["Macintosh Plus","Floral Shoppe",2011,5,11,[19,3,28,1,9,7,21,9,6,2,11]],
    ["Four Tet","Rounds",2003,5,10,[2,4,3,41,6,2,21,8,3,10]],
    ["Jamie xx","In Colour",2015,5,"Gosh|Sleep Sound|SeeSaw|Obvs|Just Saying|Stranger in a Room|Hold Tight|Loud Places|I Know There’s Gonna Be (Good Times)|The Rest Is Noise|Girl",[14,48,32,101,28,12,59,15,46,52,11]],
    ["Justice","Cross",2007,5,"Genesis|Let There Be Light|D.A.N.C.E.|Newjack|Phantom|Phantom Pt. II|Valentine|Tthhee Ppaarrttyy|DVNO|Stress|Waters of Nazareth|One Minute to Midnight",[59,4,4,4,48,30,1,38,0,32,71,10]],
    ["Caribou","Swim",2010,5,9,[22,6,4,5,55,11,16,6,27]],
    ["Kanye West","My Beautiful Dark Twisted Fantasy",2010,0,"Dark Fantasy|Gorgeous|Power|All of the Lights (Interlude)|All of the Lights|Monster|So Appalled|Devil in a New Dress|Runaway|Hell of a Life|Blame Game|Lost in the World|Who Will Survive in America",[8,6,0,2,40,24,8,3,39,0,29,1,1]],
    ["Kanye West","The College Dropout",2004,0,"Intro|We Don’t Care|Graduation Day|All Falls Down|I’ll Fly Away|Spaceship|Jesus Walks|Never Let Me Down|Get Em High|Workout Plan|The New Workout Plan|Slow Jamz|Breathe In Breathe Out|School Spirit Skit 1|School Spirit|School Spirit Skit 2|Lil Jimmy Skit|Two Words|Through the Wire|Family Business|Last Call",[24,2,24,2,21,7,8,7,18,39,7,64,22,47,5,3,58,6,43,3,54]],
    ["Kanye West","Yeezus",2013,0,"On Sight|Black Skinhead|I Am a God|New Slaves|Hold My Liquor|I’m in It|Blood on the Leaves|Guilt Trip|Send It Up|Bound 2",[34,42,40,1,12,16,4,3,3,1]],
    ["Kendrick Lamar","To Pimp a Butterfly",2015,0,"Wesley’s Theory|For Free? (Interlude)|King Kunta|Institutionalized|These Walls|u|Alright|For Sale? (Interlude)|Momma|Hood Politics|How Much a Dollar Cost|Complexion (A Zulu Love)|The Blacker the Berry|You Ain’t Gotta Lie (Momma Said)|i|Mortal Man",[29,22,42,36,6,7,47,31,4,23,3,52,12,7,21,51]],
    ["Kendrick Lamar","good kid, m.A.A.d city",2012,0,"Sherane a.k.a Master Splinter’s Daughter|Bitch, Don’t Kill My Vibe|Backseat Freestyle|The Art of Peer Pressure|Money Trees|Poetic Justice|Good Kid|m.A.A.d City|Swimming Pools (Drank)|Sing About Me, I’m Dying of Thirst|Real|Compton",[52,5,16,36,4,23,76,1,25,33,11,41]],
    ["Madvillain","Madvillainy",2004,0,22,[9,3,1,22,2,8,16,11,4,19,11,8,23,27,27,27,11,25,4,3,6,1]],
    ["J Dilla","Donuts",2006,0,31,[2,0,0,8,10,10,1,5,5,7,2,0,7,2,9,8,5,0,12,10,9,9,7,9,3,7,5,12,0,10,9]],
    ["A Tribe Called Quest","The Low End Theory",1991,0,"Excursions|Buggin’ Out|Rap Promoter|Butter|Verses from the Abstract|Show Business|Vibes and Stuff|The Infamous Date Rape|Check the Rhime|Everything Is Fair|Jazz (We’ve Got)|Skypager|What?|Scenario",[15,56,11,20,1,8,33,4,34,18,37,51,21,9]],
    ["Outkast","Aquemini",1998,0,16,[10,49,6,62,22,14,7,12,27,7,19,24,9,18,11,20]],
    ["Tyler, the Creator","Igor",2019,0,"Igor’s Theme|Earfquake|I Think|Exactly What You Run From You End Up Chasing|Running Out of Time|New Magic Wand|A Boy Is a Gun|Puppet|What’s Good|Gone, Gone / Thank You|I Don’t Love You Anymore|Are We Still Friends?",[22,1,1,7,15,6,7,1,0,15,14,1]],
    ["Travis Scott","Astroworld",2018,0,"Stargazing|Carousel|Sicko Mode|R.I.P. Screw|Stop Trying to Be God|No Bystanders|Skeletons|Wake Up|5% Tint|NC-17|Astrothunder|Yosemite|Can’t Say|Who? What!|Butterfly Effect|Houstonfornication|Coffee Bean",[11,28,67,5,40,34,26,16,14,20,7,15,19,8,9,16,73]],
    ["Frank Ocean","Blonde",2016,1,"Nikes|Ivy|Pink + White|Be Yourself|Solo|Skyline To|Self Control|Good Guy|Nights|Solo (Reprise)|Pretty Sweet|Facebook Story|Close to You|White Ferrari|Seigfried|Godspeed|Futura Free",[20,37,67,26,20,2,9,4,2,6,31,7,16,4,10,10,3]],
    ["Frank Ocean","Channel Orange",2012,1,"Start|Thinkin Bout You|Fertilizer|Sierra Leone|Sweet Life|Not Just Money|Super Rich Kids|Pilot Jones|Crack Rock|Pyramids|Lost|White|Monks|Bad Religion|Pink Matter|Forrest Gump|End",[7,85,176,171,30,51,12,5,54,153,39,28,91,6,59,13,137]],
    ["D’Angelo","Voodoo",2000,1,"Playa Playa|Devil’s Pie|Left & Right|The Line|Send It On|Chicken Grease|One Mo’Gin|The Root|Spanish Joint|Feel Like Makin’ Love|Greatdayndamornin’/Booty|Untitled (How Does It Feel)|Africa",[7,10,14,0,18,0,1,1,8,4,7,2,15]],
    ["SZA","Ctrl",2017,1,"Supermodel|Love Galore|Doves in the Wind|Drew Barrymore|Prom|The Weekend|Go Gina|Garden (Say It Like Dat)|Broken Clocks|Anything|Wavy (Interlude)|Normal Girl|Pretty Little Birds|20 Something",[9,5,18,1,13,0,6,9,11,9,4,8,5,7]],
    ["Amy Winehouse","Back to Black",2006,1,"Rehab|You Know I’m No Good|Me & Mr Jones|Just Friends|Back to Black|Love Is a Losing Game|Tears Dry on Their Own|Wake Up Alone|Some Unholy War|He Can Only Hold Her|Addicted",[3,7,4,0,3,9,1,0,5,1,1]],
    ["Marvin Gaye","What’s Going On",1971,1,"What’s Going On|What’s Happening Brother|Flyin’ High (In the Friendly Sky)|Save the Children|God Is Love|Mercy Mercy Me (The Ecology)|Right On|Wholy Holy|Inner City Blues (Make Me Wanna Holler)",[40,19,13,1,20,17,1,14,27]],
    ["Beyoncé","Lemonade",2016,1,"Pray You Catch Me|Hold Up|Don’t Hurt Yourself|Sorry|6 Inch|Daddy Lessons|Love Drought|Sandcastles|Forward|Freedom|All Night|Formation",[99,8,63,84,100,55,39,17,23,72,32,15]],
    ["Miles Davis","Kind of Blue",1959,2,"So What|Freddie Freeloader|Blue in Green|All Blues|Flamenco Sketches",[62,89,4,13,4]],
    ["John Coltrane","A Love Supreme",1965,2,"Acknowledgement|Resolution|Pursuance|Psalm",[18,4,2,20]],
    ["Bill Evans Trio","Sunday at the Village Vanguard",1961,2,6,[45,10,11,13,39,54]],
    ["Nina Simone","Pastel Blues",1965,2,9,[3,3,7,2,1,6,17,6,3]],
    ["Kamasi Washington","The Epic",2015,2,17,[18,6,9,13,3,77,3,54,10,50,13,2,86,27,19,15,16]],
    ["Hans Zimmer","Interstellar",2014,3,16,[3,56,1,3,9,52,12,8,45,23,48,67,13,6,9,3]],
    ["Joe Hisaishi","Spirited Away",2001,3,21,[32,24,41,5,43,2,44,4,39,2,33,3,8,0,7,28,2,34,5,18,2]],
    ["Max Richter","The Blue Notebooks",2004,3,"The Blue Notebooks|On the Nature of Daylight|Horizon Variations|Shadow Journal|Iconography|Vladimir’s Blues|Arboretum|Old Song|Written on the Sky|The Trees|Organum",[0,16,24,1,7,8,1,1,10,4,1]],
    ["Ólafur Arnalds","re:member",2018,3,12,[0,2,5,2,6,4,1,0,5,1,2,1]],
    ["Bon Iver","For Emma, Forever Ago",2007,4,"Flume|Lump Sum|Skinny Love|The Wolves (Act I and II)|Blindsided|Creature Fear|Team|For Emma|Re: Stacks",[1,10,6,2,2,6,2,4,6]],
    ["Fleet Foxes","Fleet Foxes",2008,4,"Sun It Rises|White Winter Hymnal|Ragged Wood|Tiger Mountain Peasant Song|Quiet Houses|He Doesn’t Know Why|Heard Them Stirring|Your Protector|Meadowlarks|Blue Ridge Mountains|Oliver James",[5,4,7,3,7,6,4,3,9,12,4]],
    ["Sufjan Stevens","Carrie & Lowell",2015,4,"Death with Dignity|Should Have Known Better|All of Me Wants All of You|Drawn to the Blood|Eugene|Fourth of July|The Only Thing|Carrie & Lowell|John My Beloved|No Shade in the Shadow of the Cross|Blue Bucket of Gold",[6,28,22,17,12,3,15,25,19,5,6]],
    ["Phoebe Bridgers","Punisher",2020,4,"DVD Menu|Garden Song|Kyoto|Punisher|Halloween|Chinese Satellite|Moon Song|Savior Complex|ICU|Graceland Too|I Know the End",[192,158,123,134,18,171,179,10,93,206,12]],
    ["Johnny Cash","American IV: The Man Comes Around",2002,4,15,[6,25,22,4,2,18,2,1,1,7,12,8,8,3,31]],
    ["Lorde","Melodrama",2017,7,"Green Light|Sober|Homemade Dynamite|The Louvre|Liability|Hard Feelings/Loveless|Sober II (Melodrama)|Writer in the Dark|Supercut|Liability (Reprise)|Perfect Places",[9,2,1,7,2,5,0,2,3,3,1]],
    ["Charli XCX","Brat",2024,7,"360|Club Classics|Sympathy Is a Knife|I Might Say Something Stupid|Talk Talk|Von Dutch|Everything Is Romantic|Rewind|So I|Girl, So Confusing|Apple|B2b|Mean Girls|I Think About It All the Time|365",[10,74,93,34,105,29,70,42,11,40,109,14,30,60,52]],
    ["Carly Rae Jepsen","Emotion",2015,7,"Run Away with Me|Emotion|I Really Like You|Gimmie Love|All That|Boy Problems|Making the Most of the Night|Your Type|Let’s Get Lost|LA Hallucinations|Warm Blood|When I Needed You",[18,0,6,1,25,27,12,0,1,26,20,9]],
    ["Robyn","Body Talk",2010,7,15,[7,0,18,33,47,0,0,11,1,2,10,0,6,15,3]],
    ["Buena Vista Social Club","Buena Vista Social Club",1997,8,14,[4,0,4,1,1,7,2,7,4,9,6,4,4,8]],
    ["Fela Kuti","Zombie",1976,8,4,[15,9,41,53]],
  ];
  function rng(seed) {
    return function () {
      seed |= 0; seed = seed + 0x6D2B79F5 | 0;
      let t = Math.imul(seed ^ seed >>> 15, 1 | seed);
      t = t + Math.imul(t ^ t >>> 7, 61 | t) ^ t;
      return ((t ^ t >>> 14) >>> 0) / 4294967296;
    };
  }
  const R = rng(20261130);
  const gauss = () => { let u = 0, v = 0; while (!u) u = R(); while (!v) v = R(); return Math.sqrt(-2 * Math.log(u)) * Math.cos(2 * Math.PI * v); };
  const albums=[],tracks=[];
  const now=Date.UTC(2026,10,30,22)/1000;
  const famCenter = families.map((_, i) => {
    const a = (i / families.length) * Math.PI * 2 + 0.4;
    const r = 0.48 + (i % 3) * 0.12;
    return [Math.cos(a) * r, (i % 2 ? 0.18 : -0.12) + gauss() * 0.06, Math.sin(a) * r];
  });
  releases.forEach(([artist,album,year,fam,songs,plays],index)=>{
    const key='a'+(index+1);
    const names=typeof songs==='string'?songs.split('|'):Array.from({length:songs},(_,i)=>'Track '+(i+1));
    R(); // Original album popularity roll.
    const c=famCenter[fam];
    const knot=[c[0]+gauss()*.16,c[1]+gauss()*.14,c[2]+gauss()*.16];
    const added=now-Math.floor(R()**1.3*1400)*86400;
    const format=R()>.35?'FLAC 16/44.1':R()>.5?'FLAC 24/96':'FLAC 24/48';
    albums.push([key,album,artist,null,year,fam,added,format]);
    names.forEach((title,i)=>{
      R(); // Original per-song play roll, now in the row above.
      const length=Math.round(150+R()*230+(fam===2||fam===3?R()*300:0));
      const bpm=Math.round(70+R()*90);
      const point=[knot[0]+gauss()*.07,knot[1]+gauss()*.06,knot[2]+gauss()*.07];
      tracks.push(['t'+(tracks.length+1),title,key,null,null,i+1,length,plays[i],bpm,1,point]);
    });
  });
  return {families,albums,tracks};
}
