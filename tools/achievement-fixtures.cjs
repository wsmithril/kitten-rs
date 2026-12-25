const{reference,root}=require('./reference.cjs');
const{native,seed}=require('./reference-state.cjs');
const fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict');
function queries(g){
 const a=g.achievements;
 const lifetime=g.stats.stats.map(row=>row.calculate?row.calculate(g):row.val);
 const display=g.toDisplaySeconds;g.toDisplaySeconds=v=>v;
 let current;
 try{current=g.stats.statsCurrent.map(row=>row.calculate?row.calculate(g):row.val);}finally{g.toDisplaySeconds=display;}
 return{awards:a.achievements.map(row=>({id:row.name,ordinary:!!row.condition?.call(a),star:!!row.starCondition?.call(a)})),badges:a.badges.map(row=>({id:row.name,earned:!!row.condition?.call(a)})),lifetime,current};
}
const cases=[
 {name:'empty'},
 {name:'statistics_and_achievement_pages',setup:{techs:['math'],resources:{unicorns:1}},prepare:g=>{g.achievements.unlockAchievement('unicornConspiracy');g.stats.getStat('totalResets').val=4;}},
 {name:'religious_resources_and_sorrow_threshold',setup:{resources:{unicorns:1,tears:1,alicorn:42,timeCrystal:1,necrocorn:1,sorrow:100},religion:{faith:696342}}},
 {name:'iron_will_industrial_awards',setup:{buildings:{mine:1,warehouse:1,steamworks:1,pasture:45,magneto:1,factory:1,ziggurat:1}},prepare:g=>{g.ironWill=true;g.village.maxKittens=1;}},
 {name:'celestial_iron_will_star',setup:{resources:{paragon:9}},prepare:g=>{for(const name of ['moonMission','orbitalLaunch'])Object.assign(g.space.getProgram(name),{val:1,on:1});}},
 {name:'celestial_no_star',setup:{resources:{paragon:10},calendar:{year:2}},prepare:g=>{g.ironWill=false;g.startedWithoutChronospheres=false;for(const name of ['moonMission','orbitalLaunch'])Object.assign(g.space.getProgram(name),{val:1,on:1});}},
 {name:'astronomy_before_seti',setup:{buildings:{observatory:100}}},
 {name:'astronomy_after_seti',setup:{buildings:{observatory:100},upgrades:['seti']}},
 {name:'large_peaceful_population',setup:{buildings:{hut:500,field:1000},kittens:1000,resources:{catnip:5000,alicorn:0}}},
 {name:'deaths_and_special_modes',prepare:g=>{g.deadKittens=666666;g.cheatMode=true;g.systemShockMode=true;}},
 {name:'high_happiness',setup:{buildings:{hut:18,field:100},kittens:36,resources:{catnip:5000}},prepare:g=>{g.village.happiness=5;}},
 {name:'time_and_lifetime_milestones',setup:{calendar:{year:40000},karma_kittens:30},prepare:g=>{g.stats.getStat('totalResets').val=50;g.stats.getStat('totalYears').val=40000;g.calendar.festivalDays=40000;g.time.flux=-5;g.diplomacy.get('leviathans').energy=1000;}},
 {name:'space_badges',prepare:g=>{g.space.getPlanet('furthestRing').reached=true;g.space.getPlanet('dune').reached=true;}},
 {name:'rare_fur_and_trait',setup:{buildings:{hut:1,field:10},kittens:1,resources:{catnip:5000}},prepare:g=>{const c=g.village.sim.kittens[0];c.color=3;c.trait=c.traits.find(t=>t.name==='none');g.village.makeLeader(c);}},
 {name:'challenge_milestones',prepare:g=>{for(const c of g.challenges.challenges.slice(1,6))Object.assign(c,{on:20,researched:true});}},
 {name:'legacy_badge_and_independent_star',prepare:g=>{g.achievements.unlockBadge('betterSafeThanSorry');g.achievements.unlockStarAchievement('betterSafeThanSorry');}},
 {name:'year_boundary_achievement_timer',setup:{calendar:{year:39999,season:3,day:99.9}},steps:51},
];
const scenarios=[];
for(const test of cases)for(const draw of [.5,.01]){
 const{game:g,sandbox:s}=reference();seed(g,test.setup);test.prepare?.(g);s.Math.random=()=>draw;g.rand=ratio=>Math.floor(draw*ratio);
 const scenario={name:`${test.name}_${draw}`,initial:native(g),queries:queries(g),draw,steps:[]};
 for(const ticks of [1,test.steps||50]){for(let n=0;n<ticks;n++)g.tick();const state=native(g);scenario.steps.push({ticks,achievements:state.achievements,statistics:state.statistics,queries:queries(g)});}
 scenarios.push(scenario);
}
const file=path.join(root,'crates/kitten-core/tests/fixtures/achievements-alpha-r3.json'),data=JSON.stringify({scenarios},null,2)+'\n';
if(process.argv.includes('--check'))assert.equal(fs.readFileSync(file,'utf8'),data);else fs.writeFileSync(file,data);
console.log(`${scenarios.length} achievement, badge and statistics scenarios ${process.argv.includes('--check')?'verified':'generated'}.`);
