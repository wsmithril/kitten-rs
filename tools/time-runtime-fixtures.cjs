const {reference,root}=require('./reference.cjs');
const {native,seed,catalog}=require('./reference-state.cjs');
const fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict');

const shatterPrices=[];
for(const completions of [0,1,10])for(const active of [false,true])for(const year of [0,39999,40000,41000,1e6])for(const impedances of [0,3]){
 const {game:g,sandbox:s}=reference();
 seed(g,{upgrades:['chronoforge'],challenge_completions:{'1000Years':completions},challenges:active?['1000Years']:[],calendar:{year}});
 Object.assign(g.time.getCFU('temporalImpedance'),{val:impedances,on:impedances});g.calculateAllEffects();
 const controller=new s.classes.ui.time.ShatterTCBtnController(g),model=controller.fetchModel({prices:[{name:'timeCrystal',val:1}]});
 const context={name:`shatter_prices_${completions}_${active}_${year}_impedances_${impedances}`,initial:native(g),cases:[]};
 for(const heat of [0,99.99,100,100.01,1e6])for(const amount of [1,5,45,500,1e6]){
  g.time.heat=heat;
  context.cases.push({heat,amount,expected:controller.getPricesMultiple(model,amount)});
 }
 shatterPrices.push(context);
}
const upgradePrices=[];
for(const count of [0,1,10,100])for(const burned of [0,100,1e6])for(const completions of [0,25,100]){
 const {game:g,sandbox:s}=reference();
 seed(g,{upgrades:['chronoforge'],resources:{burnedParagon:burned},challenge_completions:{'1000Years':completions}});
 for(const row of [...g.time.chronoforgeUpgrades,...g.time.voidspaceUpgrades])Object.assign(row,{val:count,on:count});
 g.calculateAllEffects();
 const contexts=[['chronoforge',g.time.chronoforgeUpgrades,s.classes.ui.time.ChronoforgeBtnController],['void_space',g.time.voidspaceUpgrades,s.classes.ui.time.VoidSpaceBtnController]];
 const expected=[];
 for(const[kind,rows,Controller]of contexts)for(const row of rows){const c=new Controller(g),m=c.fetchModel({id:row.name});expected.push({upgrade:{[kind]:row.name},prices:c.getPrices(m).map(({name,val})=>({name,val})),togglable:!!row.togglable,automation:typeof row.isAutomationEnabled==='boolean'?row.isAutomationEnabled:null,can_sell:c.hasSellLink(m)});}
 upgradePrices.push({name:`time_upgrade_prices_${count}_${burned}_${completions}`,initial:native(g),expected});
}
function controller(g,s,upgrade){const[[kind,id]]=Object.entries(upgrade);const Controller=kind==='chronoforge'?s.classes.ui.time.ChronoforgeBtnController:s.classes.ui.time.VoidSpaceBtnController;const c=new Controller(g);return[c,c.fetchModel({id}),kind];}
function operation(g,s,op){
 const[kind,value]=typeof op==='string'?[op]:Object.entries(op)[0];
 if(kind==='build'){
  const[c,m,group]=controller(g,s,value.upgrade);
  if(!m.metadata.unlocked||group==='chronoforge'&&!g.workshop.get('chronoforge').researched||group==='void_space'&&!g.science.get('voidSpace').researched&&!g.time.getVSU('usedCryochambers').val)return false;
  const before=m.metadata.val;c.build(m,value.amount==='all'?10000:value.amount.count);return m.metadata.val>before;
 }
 if(kind==='toggle'){
  const[c,m]=controller(g,s,value);if(!m.metadata.unlocked||!m.metadata.togglable||!m.metadata.val)return false;
  if(m.metadata.on)c.offAll(m);else c.on(m,m.metadata.val);return true;
 }
 if(kind==='automate'){
  const c=new s.classes.ui.time.ChronoforgeBtnController(g),m=c.fetchModel({id:value});
  if(!m.metadata.unlocked||typeof m.metadata.isAutomationEnabled!=='boolean')return false;c.handleToggleAutomationLinkClick(m);return true;
 }
 if(kind==='fix'){
  const c=new s.classes.ui.time.FixCryochamberBtnController(g),m=c.fetchModel({});const old=g.opts.batchSize;g.opts.batchSize=value.count||1;
  try{return c.buyItem(m,value==='all'?{shiftKey:true}:{ctrlKey:true}).itemBought;}finally{g.opts.batchSize=old;}
 }
 if(kind==='acceleration'){new s.classes.ui.time.AccelerateTimeBtnController(g).buyItem();return true;}
 if(kind==='gain_flux'){g.time.gainTemporalFlux(s.Date.now()-value);return true;}
 if(kind==='pause_at'){s.Date.now=()=>value;g.togglePause();return true;}
 if(kind==='shatter_tc'){
  const c=new s.classes.ui.time.ShatterTCBtnController(g),m=c.fetchModel({prices:[{name:'timeCrystal',val:1}]});
  if(!g.workshop.get('chronoforge').researched||!g.resPool.get('timeCrystal').unlocked)return false;
  const before=g.calendar.year;c.doShatterAmt(m,value);return g.calendar.year>before;
 }
 if(kind==='shatter_heat'){
  const c=new s.classes.ui.time.UseHeatBtnController(g),m=c.fetchModel({});
  if(!g.workshop.get('chronoforge').researched||!g.workshop.get('tachyonModerator').researched)return false;
  const before=g.calendar.year;c.doShatterAmt(m,value);return g.calendar.year>before;
 }
 if(kind==='clock_at'){s.Date.now=()=>value;g.tick();return true;}
 if(kind==='ticks'){for(let i=0;i<value;i++)g.tick();return true;}
 throw new Error(`Unknown Time operation ${kind}`);
}
const resources=Object.fromEntries(catalog.resources.map(row=>[row.name,1e12]));
const base={upgrades:['chronoforge'],techs:['calendar','voidSpace'],buildings:{chronosphere:10},resources};
const definitions=[
 {name:'build_temporal_batteries',setup:base,steps:[{build:{upgrade:{chronoforge:'temporalBattery'},amount:{count:3}}},{build:{upgrade:{chronoforge:'temporalBattery'},amount:'all'}}]},
 {name:'time_boilers_and_furnaces',setup:base,steps:[{build:{upgrade:{chronoforge:'blastFurnace'},amount:{count:3}}},{build:{upgrade:{chronoforge:'timeBoiler'},amount:{count:4}}},{toggle:{chronoforge:'timeBoiler'}},{build:{upgrade:{chronoforge:'timeBoiler'},amount:{count:2}}},{toggle:{chronoforge:'timeBoiler'}}]},
 {name:'controlled_delay_limit_and_automation',setup:base,prepare:g=>{g.time.getCFU('controlledDelay').unlocked=true;},steps:[{build:{upgrade:{chronoforge:'controlledDelay'},amount:'all'}},{build:{upgrade:{chronoforge:'controlledDelay'},amount:{count:1}}},{automate:'controlledDelay'}]},
 {name:'temporal_accelerator_mode_switch',setup:base,prepare:g=>{g.time.getCFU('temporalAccelerator').unlocked=true;},steps:[{build:{upgrade:{chronoforge:'temporalAccelerator'},amount:{count:2}}},{automate:'temporalAccelerator'},{automate:'temporalAccelerator'}]},
 {name:'cryochambers_dynamic_cap_and_karma_discount',setup:{...base,resources:{...resources,burnedParagon:1e6}},steps:[{build:{upgrade:{void_space:'cryochambers'},amount:'all'}},{build:{upgrade:{void_space:'cryochambers'},amount:{count:1}}}]},
 {name:'fix_cryochambers_does_not_require_room',setup:base,prepare:g=>{Object.assign(g.time.getVSU('usedCryochambers'),{val:20,on:20,unlocked:true});},steps:[{fix:{count:3}},{fix:'all'}]},
 {name:'fix_cryochambers_requires_resources',setup:{...base,resources:{temporalFlux:2999,timeCrystal:100,void:500}},prepare:g=>{Object.assign(g.time.getVSU('usedCryochambers'),{val:1,on:1,unlocked:true});},steps:[{fix:{count:1}}]},
 {name:'cryochambers_break_iron_will',setup:base,steps:[{build:{upgrade:{void_space:'cryochambers'},amount:{count:1}}}]},
 {name:'time_acceleration_toggle_no_flux',steps:['acceleration']},
 {name:'time_acceleration_toggle_with_flux',setup:{resources:{temporalFlux:10}},steps:['acceleration','acceleration']},
 {name:'flux_gain_requires_calendar',steps:[{gain_flux:60000}]},
 {name:'flux_gain_rounding_and_cap',setup:{techs:['calendar']},steps:[{gain_flux:5999},{gain_flux:6000},{gain_flux:60000},{gain_flux:1e10}]},
 {name:'flux_gain_from_accelerator_owned_disabled',setup:base,prepare:g=>{Object.assign(g.time.getCFU('temporalAccelerator'),{val:20,on:0});g.calculateAllEffects();},steps:[{gain_flux:60000}]},
 {name:'pause_and_resume_flux_gain',setup:{techs:['calendar']},steps:[{pause_at:1798070400000},{pause_at:1798071000000}]},
];
for(const row of [...catalog.chronoforge,...catalog.void_space]){
 const group=catalog.chronoforge.some(c=>c.name===row.name)?'chronoforge':'void_space';
 definitions.push({name:`build_${group}_${row.name}`,setup:base,prepare:g=>{const r=group==='chronoforge'?g.time.getCFU(row.name):g.time.getVSU(row.name);r.unlocked=true;},steps:[{build:{upgrade:{[group]:row.name},amount:{count:2}}}]});
}
for(const grouped of [false,true])for(const amount of [1,5,45,500])definitions.push({name:`shatter_${grouped?'grouped':'sequential'}_${amount}`,setup:{...base,calendar:{year:997,season:2,day:50.5}},prepare:g=>{g.resPool.get('timeCrystal').unlocked=true;g.time.testShatter=grouped?1:0;},steps:[{shatter_tc:amount}]});
for(const grouped of [false,true])definitions.push(
 {name:`shatter_resource_recovery_${grouped}`,setup:{...base,buildings:{field:50,hut:3,chronosphere:10,smelter:2},calendar:{year:999,season:3,day:50}},prepare:g=>{g.resPool.get('timeCrystal').unlocked=true;Object.assign(g.time.getCFU('ressourceRetrieval'),{val:20,on:20});g.calculateAllEffects();g.time.testShatter=grouped?1:0;},steps:[{shatter_tc:45}]},
 {name:`furnace_heat_shatter_${grouped}`,setup:{...base,upgrades:['chronoforge','tachyonModerator']},prepare:g=>{g.time.getCFU('blastFurnace').heat=5000;g.time.testShatter=grouped?1:0;},steps:[{shatter_heat:5},{shatter_heat:45}]},
 {name:`shatter_1000_years_completion_${grouped}`,setup:{...base,challenges:['1000Years'],calendar:{year:995,season:3,day:99}},prepare:g=>{g.resPool.get('timeCrystal').unlocked=true;g.time.testShatter=grouped?1:0;},steps:[{shatter_tc:5}]}
);
definitions.push({name:'shatter_queue_housing_confirmation',setup:{...base,techs:['calendar','archery']},prepare:g=>{g.resPool.get('timeCrystal').unlocked=true;g.bld.get('hut').unlocked=true;g.time.queue.addToQueue('hut','buildings');},steps:[{shatter_tc:1}]});
for(const accelerated of [false,true])for(const flux of [0,1,20])definitions.push({name:`accelerated_frames_${accelerated}_${flux}`,setup:{...base,resources:{catnip:5000,temporalFlux:flux}},prepare:g=>{g.time.isAccelerated=accelerated;},steps:[{ticks:1},{ticks:1},{ticks:5}]});
for(const grouped of [false,true])for(const enabled of [false,true])definitions.push({name:`furnace_runtime_${grouped}_${enabled}`,setup:base,prepare:g=>{Object.assign(g.time.getCFU('blastFurnace'),{val:2,on:0,isAutomationEnabled:enabled,heat:1200});Object.assign(g.time.getCFU('controlledDelay'),{val:3,on:3,delayTicks:1});g.time.heat=100;g.calculateAllEffects();g.time.testShatter=grouped?1:0;},steps:[{ticks:1},{ticks:1},{ticks:3},{ticks:1}]});
for(const elapsed of [0,4999,5000,6000,10000000,1e9])for(const enabled of [false,true])definitions.push({name:`redshift_threshold_${elapsed}_${enabled}`,setup:{buildings:{field:10,hut:3},techs:['calendar'],resources:{catnip:5000}},prepare:g=>{g.opts.enableRedshift=enabled;},steps:[{clock_at:1798070400000+elapsed}]});
for(const year of [0,1000])definitions.push({name:`redshift_cap_${year}`,setup:{buildings:{field:10,hut:3},techs:['calendar'],calendar:{year,season:2,day:45.6},resources:{catnip:5000}},prepare:g=>{g.opts.enableRedshift=true;},steps:[{clock_at:1799070400000}]});
for(const automation of [false,true])definitions.push({name:`redshift_steamworks_${automation}`,setup:{...base,buildings:{field:100,hut:10,logHouse:10,library:5,mine:10,lumberMill:10,smelter:10,steamworks:10},upgrades:['chronoforge','factoryAutomation','pneumaticPress','advancedAutomation'],resources:{wood:1e6,minerals:1e6,iron:1e6,catnip:1e6}},prepare:g=>{g.opts.enableRedshift=true;g.bld.get('steamworks').isAutomationEnabled=automation;},steps:[{clock_at:1798072000000}]});
for(const siphoning of [false,true])for(const necrocorns of [0,1,100])definitions.push({name:`redshift_corruption_${siphoning}_${necrocorns}`,setup:{...base,ziggurat:{marker:100,blackPyramid:1},resources:{catnip:5000,alicorn:10000,necrocorn:necrocorns},policies:siphoning?['siphoning']:[],pacts:{pactOfCleansing:1},debt:2.5},prepare:g=>{g.opts.enableRedshift=true;},steps:[{clock_at:1798071200000}]});
definitions.push({name:'redshift_queue',setup:{buildings:{field:100,lumberMill:10},techs:['calendar'],resources:{catnip:1e6,wood:0}},prepare:g=>{g.opts.enableRedshift=true;g.bld.get('field').unlocked=true;g.time.queue.addToQueue('field','buildings');g.time.queue.addToQueue('field','buildings');},steps:[{clock_at:1798072000000}]});
definitions.push({name:'redshift_negative_pollution_then_normal_clamp',setup:{...base,buildings:{factory:1},upgrades:['chronoforge','carbonSequestration'],challenges:['postApocalypse'],pollution:10,resources:{catnip:5000}},prepare:g=>{g.opts.enableRedshift=true;},steps:[{clock_at:1798071200000},{clock_at:1798071200200}]});
for(const grouped of [false,true])definitions.push({name:`shatter_paradox_badge_and_leader_${grouped}`,setup:{...base,buildings:{hut:1},kittens:1,calendar:{year:0,day:-5}},prepare:g=>{g.time.testShatter=grouped?1:0;g.resPool.get('timeCrystal').unlocked=true;g.village.leader=g.village.sim.kittens[0];g.village.leader.isLeader=true;},steps:[{shatter_tc:500}]});
for(const grouped of [false,true])definitions.push({name:`shatter_compression_and_ai_${grouped}`,setup:{...base,buildings:{chronosphere:10,field:100,aiCore:3},challenge_completions:{'1000Years':10},resources:{...resources,gflops:Math.exp(20)}},prepare:g=>{g.time.testShatter=grouped?1:0;g.resPool.get('timeCrystal').unlocked=true;Object.assign(g.time.getCFU('ressourceRetrieval'),{val:20,on:20});g.bld.get('aiCore').updateEffects(g.bld.get('aiCore'),g);g.updateCaches();},steps:[{shatter_tc:45}]});
for(const grouped of [false,true])for(const automatic of [false,true])definitions.push({name:`redshift_heat_shatter_${grouped}_${automatic}`,setup:base,prepare:g=>{g.opts.enableRedshift=true;g.time.testShatter=grouped?1:0;Object.assign(g.time.getCFU('blastFurnace'),{val:2,on:2,heat:10,isAutomationEnabled:automatic});g.time.heat=100000;g.calculateAllEffects();g.time.testShatter=grouped?1:0;},steps:[{clock_at:1798072000000}]});
for(const redshift of [false,true])definitions.push({name:`bulk_engineers_${redshift}`,setup:{...base,buildings:{field:100,hut:5,workshop:1,factory:2},techs:['calendar','mechanization'],upgrades:['chronoforge','chronoEngineers'],kittens:2,jobs:{engineer:2},resources:{...resources,wood:0}},prepare:g=>{g.opts.enableRedshift=redshift;g.resPool.get('timeCrystal').unlocked=true;Object.assign(g.time.getCFU('ressourceRetrieval'),{val:20,on:20});for(const cat of g.village.sim.kittens)cat.engineerSpeciality='wood';Object.assign(g.workshop.getCraft('wood'),{value:2,progress:.9999});g.village.updateResourceProduction();g.updateCaches();},steps:[redshift?{clock_at:1798072000000}:{shatter_tc:45}]});
for(const enabled of [false,true])definitions.push({name:`redshift_gflops_${enabled}`,setup:{...base,buildings:{aiCore:3},resources:{gflops:100}},prepare:g=>{g.opts.enableRedshift=true;g.opts.enableRedshiftGflops=enabled;},steps:[{clock_at:1798072000000}]});
const scenarios=[];
for(const test of definitions){const{game:g,sandbox:s}=reference();seed(g,test.setup);test.prepare?.(g);const requests=[];s.dojo.Deferred=class{callback(value){this.value=value;}};g.ui.confirm=(_title,_text,yes,no)=>requests.push({yes,no});const scenario={name:test.name,initial:native(g),steps:[]};for(const op of test.steps){const before=requests.length,succeeds=operation(g,s,op),housing_confirmation=requests.length>before?{bonfire:g.time.queue.queueItems[0].name}:null;scenario.steps.push({operation:op,succeeds,housing_confirmation,expected:native(g)});}scenarios.push(scenario);}
const file=path.join(root,'crates/kitten-core/tests/fixtures/time-runtime-alpha-r3.json'),data=JSON.stringify({shatter_prices:shatterPrices,upgrade_prices:upgradePrices,scenarios},null,2)+'\n';
if(process.argv.includes('--check'))assert.equal(fs.readFileSync(file,'utf8'),data);else fs.writeFileSync(file,data);
console.log(`${shatterPrices.reduce((sum,c)=>sum+c.cases.length,0)} Shatter prices, ${upgradePrices.reduce((sum,c)=>sum+c.expected.length,0)} upgrade prices and ${scenarios.length} Time runtime scenarios ${process.argv.includes('--check')?'verified':'generated'}.`);
