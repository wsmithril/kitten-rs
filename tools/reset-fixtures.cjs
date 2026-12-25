const {reference,root}=require('./reference.cjs');
const {native,seed,catalog}=require('./reference-state.cjs');
const fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict');
const key='com.nuclearunicorn.kittengame.savedata';
function reset(context,mode){
 const {game:g}=context;
 const confirm=g.ui.confirm,automatic=g.resetAutomatic;
 g.ui.confirm=(_title,_text,yes)=>yes();g.resetAutomatic=()=>g._resetInternal();
 try{
  if(mode==='normal')g.reset();else g.challenges.applyPending(mode==='iron_will');
 }finally{g.ui.confirm=confirm;g.resetAutomatic=automatic;}
 const fresh=reference();
 fresh.sandbox.LCstorage[key]=context.sandbox.LCstorage[key];
 assert.equal(fresh.game.load(),true,'reset save reloads');
 assert.equal(fresh.game.currentSaveIsBroken,false);
 return fresh;
}
function snapshot(g){
 const state=native(g);
 return {resources:state.resources,statistics:state.statistics,achievements:state.achievements,
  religion:state.religion,diplomacy:state.diplomacy,buildings:state.buildings,research:state.research,
  village:state.village,queue:state.queue,items:state.items,challenges:state.challenges,
  karma_kittens:state.karma_kittens,karma_zebras:state.karma_zebras,run_origin:state.run_origin,
  iron_will:state.iron_will,pollution:state.pollution,calendar:state.calendar,ticks:state.ticks,
  paused:state.paused,observe_remaining:state.observe_remaining,workshop_capacities:state.workshop_capacities,
  time:state.time,space:state.space,effects:state.effects,market:state.market};
}
const allResources=Object.fromEntries(catalog.resources.map((row,i)=>[row.name,10000+i*.25]));
const base={buildings:{field:100,hut:50,library:2,workshop:3,chronosphere:2},techs:['calendar','agriculture','archery','chronophysics','metaphysics'],resources:{...allResources,kittens:100},kittens:100,perks:['adjustmentBureau'],religion:{faith:1e8,faithRatio:1e5,transcendenceTier:4}};
const cases=[
 {name:'normal_resets_quoted_market_cache',mode:'normal',prepare:g=>{g.server.bcoinPrice=12345;g.opts.hodl=false;}},
 {name:'empty_normal',mode:'normal'},
 {name:'normal_without_retention',mode:'normal',setup:{...base,buildings:{...base.buildings,chronosphere:0}}},
 {name:'normal_chronosphere_without_flux',mode:'normal',setup:base},
 {name:'normal_flux_and_anachronomancy',mode:'normal',setup:{...base,upgrades:['fluxCondensator'],perks:['adjustmentBureau','anachronomancy']}},
 {name:'normal_over_100_percent_retention',mode:'normal',setup:{...base,upgrades:['fluxCondensator'],buildings:{...base.buildings,chronosphere:100}}},
 {name:'normal_religion_and_statistics',mode:'normal',setup:{...base,religion_upgrades:{apocripha:1,transcendence:1},transcendence:{holyGenocide:3,blackLibrary:2,blackObelisk:5,mausoleum:1}},prepare:g=>{g.stats.getStat('totalResets').val=7;g.stats.getStat('totalParagon').val=40;g.stats.getStatCurrent('totalTrades').val=13;g.stats.getStat('totalTrades').val=27;g.achievements.unlockAchievement('unicornConspiracy');g.achievements.unlockStarAchievement('betterSafeThanSorry');g.achievements.unlockBadge('lostDates');g.achievements.getBadge('lostDates').title='⌛'.repeat(5);g.cheatMode=true;g.systemShockMode=true;}},
 {name:'normal_pending_challenges_cleared',mode:'normal',setup:base,pending:['winterIsComing','anarchy']},
 {name:'start_winter_reserves_resources',mode:'challenges',setup:{...base,upgrades:['fluxCondensator']},pending:['winterIsComing']},
 {name:'start_winter_with_iron_will_button',mode:'iron_will',setup:{...base,upgrades:['fluxCondensator']},pending:['winterIsComing']},
 {name:'iron_will_without_pending',mode:'iron_will',setup:{...base,upgrades:['fluxCondensator']}},
 {name:'atheism_completes_with_stasis_pod',mode:'normal',setup:{...base,challenges:['atheism'],buildings:{...base.buildings,stasisPod:1}}},
 {name:'atheism_does_not_complete_without_cryo',mode:'normal',setup:{...base,challenges:['atheism']}},
 {name:'pacifism_badge_without_completion',mode:'normal',setup:{...base,challenges:['pacifism']},prepare:g=>{g.stats.getStatCurrent('totalTrades').val=1;}},
 {name:'pacifism_no_badge_after_hunters',mode:'normal',setup:{...base,challenges:['pacifism']},prepare:g=>{g.stats.getStatCurrent('totalTrades').val=1;g.village.sim.hadKittenHunters=true;}},
 {name:'pacifism_completes_on_reset',mode:'normal',setup:{...base,challenges:['pacifism'],policies:['outerSpaceTreaty']},prepare:g=>{g.stats.getStatCurrent('totalTrades').val=1;}},
];
for(const mode of ['normal','challenges','iron_will'])for(const chambers of [1,3,20]){
 cases.push({name:`${mode}_cryo_${chambers}_rank_experience_favorite`,mode,setup:{...base,buildings:{field:100,hut:3,chronosphere:2},kittens:6,resources:{...allResources,kittens:6}},pending:mode==='normal'?[]:['anarchy'],prepare:g=>{
  Object.assign(g.time.getVSU('cryochambers'),{val:chambers,on:chambers,unlocked:true});
  for(const [i,c]of g.village.sim.kittens.entries()){c.exp=[100,300,200,500,400,50][i];c.rank=[0,0,1,0,1,0][i];c.favorite=i===0||i===3;}
  g.village.makeLeader(g.village.sim.kittens[0]);
 }});
}
for(const mode of ['challenges','iron_will'])for(const anarchy of [false,true])cases.push({name:`post_apocalypse_${mode}_anarchy_${anarchy}`,mode,setup:{...base,kittens:6,buildings:{field:100,hut:3,chronosphere:2},resources:{...allResources,kittens:6}},pending:anarchy?['postApocalypse','anarchy']:['postApocalypse'],prepare:g=>{Object.assign(g.time.getVSU('cryochambers'),{val:3,on:3,unlocked:true});g.village.makeLeader(g.village.sim.kittens[0]);}});
for(const counter of [0,9.75,10.1,1e-7,1e-6,1e21,1.7976931348623157e308])cases.push({name:`zebra_counter_${counter}`,mode:'normal',setup:{resources:{zebras:1},techs:['archery','chronophysics'],perks:['anachronomancy']},prepare:g=>{g.karmaZebras=counter;}});
for(const completed of [0,1,5])cases.push({name:`temporal_press_retention_${completed}`,mode:'normal',setup:{...base,challenge_completions:{'1000Years':completed}},prepare:g=>{Object.assign(g.time.getCFU('temporalPress'),{val:80,on:70,isAutomationEnabled:true});g.time.getCFU('temporalImpedance').unlocked=true;g.calculateAllEffects();}});
for(const mode of [0,1,2])cases.push({name:`shatter_mode_reload_${mode}`,mode:'normal',setup:base,prepare:g=>{g.time.testShatter=mode;}});
function existingReserves(g){
 g.challenges.reserves.reserveResources={wood:1e6,beam:100,timeCrystal:100};
 g.village.sim.addKitten();const kitten=g.village.sim.kittens.pop();
 delete kitten.job;delete kitten.engineerSpeciality;delete kitten.isLeader;
 g.challenges.reserves.reserveKittens=[kitten];g.challenges.reserves.reserveCryochambers=4;
}
for(const beforeTick of [false,true])cases.push({name:`existing_reserves_claim_${beforeTick?'before':'after'}_first_tick`,mode:'normal',setup:base,prepare:existingReserves,steps:beforeTick?[{claim:true},{ticks:1},{ticks:11}]:[{ticks:1},{claim:true},{ticks:11}]});
cases.push(
 {name:'existing_reserves_merge_with_new_challenge',mode:'challenges',setup:{...base,upgrades:['fluxCondensator']},pending:['anarchy'],prepare:existingReserves},
 {name:'existing_reserves_survive_two_resets',mode:'normal',setup:base,prepare:existingReserves,steps:[{ticks:1},{reset:'normal'},{ticks:1},{ticks:11}]},
 {name:'post_apocalypse_with_previous_reserve_kittens',mode:'challenges',setup:{...base,kittens:6,resources:{...allResources,kittens:6}},pending:['postApocalypse'],prepare:g=>{existingReserves(g);Object.assign(g.time.getVSU('cryochambers'),{val:3,on:3,unlocked:true});}},
 {name:'atheism_iron_will_ivory_tower',mode:'normal',setup:{challenges:['atheism'],buildings:{stasisPod:1}},prepare:g=>{g.ironWill=true;}},
 {name:'pacifism_black_sky_free_catpower_no_badge',mode:'normal',setup:{challenges:['blackSky','pacifism']},prepare:g=>{g.stats.getStatCurrent('totalTrades').val=1;g.diplomacy.update();}}
);
const scenarios=[];
for(const test of cases){
 const context=reference(),g=context.game;seed(g,test.setup);test.prepare?.(g);
 for(const id of test.pending||[])Object.assign(g.challenges.getChallenge(id),{unlocked:true,pending:true});
 const scenario={name:test.name,mode:test.mode,now_ms:context.sandbox.Date.now(),initial:native(g),expected:null,steps:[]};
 let fresh=reset(context,test.mode),next=fresh.game;
 scenario.expected=snapshot(next);
 for(const step of test.steps||[{ticks:1},{ticks:11}]){
  if(step.ticks!==undefined)for(let i=0;i<step.ticks;i++)next.tick();
  else if(step.claim){assert.equal(!next.challenges.anyChallengeActive()&&!next.ironWill&&!!next.challenges.reserves.reservesExist(),true);next.challenges.reserves.addReserves();}
  else if(step.reset){fresh=reset(fresh,step.reset);next=fresh.game;}
  scenario.steps.push({...step,expected:snapshot(next)});
 }
 scenarios.push(scenario);
}
const file=path.join(root,'crates/kitten-core/tests/fixtures/reset-alpha-r3.json'),data=JSON.stringify({scenarios},null,2)+'\n';
if(process.argv.includes('--check'))assert.equal(fs.readFileSync(file,'utf8'),data);else fs.writeFileSync(file,data);
console.log(`${scenarios.length} reset, challenge entry and reserve scenarios ${process.argv.includes('--check')?'verified':'generated'}.`);
