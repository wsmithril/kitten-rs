const {reference,root}=require('./reference.cjs');
const {native,seed,catalog}=require('./reference-state.cjs');
const fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict');
const clean=effects=>Object.fromEntries(Object.entries(effects||{}).map(([key,value])=>[key,Number.isFinite(value)?value:0]));
const contexts=[
 {name:'empty'},
 {name:'cf_effects_need_chronoforge',count:10},
 {name:'chronoforge_owned',count:10,setup:{upgrades:['chronoforge']}},
 {name:'owned_disabled',count:10,active:0,setup:{upgrades:['chronoforge']}},
 {name:'boiler_quadratic_effects',count:100,setup:{upgrades:['chronoforge']}},
 {name:'cryochambers_need_support',count:100},
 {name:'cryochamber_support_from_chronospheres',count:20,setup:{buildings:{chronosphere:10}}},
 {name:'cryochamber_support_from_challenge',count:20,setup:{challenge_completions:{postApocalypse:5}}},
 {name:'cryochamber_support_combined',count:100,setup:{buildings:{chronosphere:25},challenge_completions:{postApocalypse:5}}},
 {name:'blazar_time_ratio',count:10,setup:{upgrades:['chronoforge'],transcendence:{blazar:10},religion:{transcendenceTier:15}}},
 {name:'chronocontrol_bonus',count:10,setup:{upgrades:['turnSmoothly']}},
 {name:'controlled_delay_null_automation',count:5,prepare:g=>{g.time.getCFU('controlledDelay').isAutomationEnabled=null;}},
 {name:'controlled_delay_enabled_automation',count:5,prepare:g=>{g.time.getCFU('controlledDelay').isAutomationEnabled=true;}},
];
const scenarios=[];
for(const test of contexts){
 const {game:g}=reference();
 for(const row of [...g.time.chronoforgeUpgrades,...g.time.voidspaceUpgrades])Object.assign(row,{val:test.count||0,on:test.active??test.count??0});
 seed(g,test.setup);test.prepare?.(g);
 const scenario={name:test.name,initial:native(g),expected:[]};
 for(const [kind,rows,index]of [['chronoforge',g.time.chronoforgeUpgrades,0],['void_space',g.time.voidspaceUpgrades,1]])for(const row of rows){
  (row.calculateEffects||row.updateEffects)?.(row,g);
  scenario.expected.push({kind,id:row.name,effects:clean(row.effects),active:row.on,automation:typeof row.isAutomationEnabled==='boolean'?row.isAutomationEnabled:null,
   contributions:clean(Object.fromEntries(Object.keys(row.effects||{}).map(key=>[key,g.time.meta[index].provider.getEffect(row,key)]))),
   price_ratio:row.priceRatio,sources:native(g).queue.sources,time:native(g).time});
 }
 scenarios.push(scenario);
}
const presses=[];
{
 const {game:g}=reference();
 const context={initial:native(g),cases:[]};
 for(const completions of [0,1,2,50,90,100,1000])for(const blazar of [0,2,3])for(const automation of [null,false,true]){
  Object.assign(g.challenges.getChallenge('1000Years'),{on:completions,researched:completions>0});
  Object.assign(g.religion.getTU('blazar'),{val:blazar,on:blazar});
  const row=g.time.getCFU('temporalPress');row.isAutomationEnabled=automation;row.calculateEffects(row,g);
  context.cases.push({completions,blazar,automation,expected_automation:row.isAutomationEnabled,price_ratio:row.priceRatio,effects:clean(row.effects)});
 }
 presses.push(context);
}
const modes=[];
for(const mode of [0,1,2])for(const automation of [null,false,true]){
 const {game:g}=reference();g.time.testShatter=mode;g.time.getCFU('temporalAccelerator').isAutomationEnabled=automation;
 const initial=native(g),row=g.time.getCFU('temporalAccelerator');row.calculateEffects(row,g);
 modes.push({initial,expected_mode:native(g).time.shatter_mode,expected_automation:row.isAutomationEnabled});
}
const runtime=[];
for(const test of contexts.filter(row=>!row.prepare)){
 const {game:g}=reference();
 for(const row of [...g.time.chronoforgeUpgrades,...g.time.voidspaceUpgrades])Object.assign(row,{val:test.count||0,on:test.active??test.count??0});
 seed(g,test.setup);
 const scenario={name:test.name,initial:native(g),steps:[]};
 for(const ticks of [1,5,5]){
  for(let i=0;i<ticks;i++)g.tick();
  const state=native(g);scenario.steps.push({ticks,time:state.time,chronoforge:state.items.chronoforge,void_space:state.items.void_space});
 }
 runtime.push(scenario);
}
const file=path.join(root,'crates/kitten-core/tests/fixtures/time-alpha-r3.json'),data=JSON.stringify({scenarios,presses,modes,runtime},null,2)+'\n';
if(process.argv.includes('--check'))assert.equal(fs.readFileSync(file,'utf8'),data);else fs.writeFileSync(file,data);
console.log(`${scenarios.length*14} Time effect/provider queries, ${presses.reduce((n,c)=>n+c.cases.length,0)} Temporal Press configurations, ${modes.length} shatter modes, ${runtime.length} runtime scenarios ${process.argv.includes('--check')?'verified':'generated'}.`);
