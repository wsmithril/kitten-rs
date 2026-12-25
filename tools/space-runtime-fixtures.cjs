const {reference,root}=require('./reference.cjs');
const {native,seed,catalog}=require('./reference-state.cjs');
const {action:commonAction}=require('./reference-actions.cjs');
const fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict');
const disabled=new Set(['navigationRelay','spaceShuttle']);
const resources={catnip:5000,oil:1e12,manpower:1e12,science:1e12,starchart:1e12,titanium:1e12,uranium:1e12,unobtainium:1e12,concrate:1e12,alloy:1e12,kerosene:1e12,eludium:1e12,relic:1e12,thorium:1e12,antimatter:1e12};
const base={techs:catalog.techs.map(row=>row.name),resources};
function allPlanets(g){for(const row of g.space.planets){row.unlocked=row.reached=true;row.routeDays=0;}for(const row of catalog.space)g.space.getBuilding(row.name).unlocked=!disabled.has(row.name);}
function owned(g,id,count,on=count){Object.assign(g.space.getBuilding(id),{val:count,on,unlocked:!disabled.has(id)});}
function finish(g){g.calculateAllEffects();g.village.maxKittens=Math.floor(g.getEffect('maxKittens'));g.village.sim.maxKittens=g.village.calculateSimMaxKittens();g.village.updateHappines();g.village.updateResourceProduction();g.updateCaches();for(const row of g.resPool.resources)g.resPool.updateMaxValue(row);}
function perform(g,s,op){
 const [kind,arg]=Object.entries(op)[0];
 if(kind==='fast_forward'){g.space.fastforward(arg);return true;}
 if(kind==='launch_mission'){
  const row=g.space.getProgram(arg);if(!g.science.get('rocketry').researched||!row.unlocked)return false;
  const c=new s.com.nuclearunicorn.game.ui.SpaceProgramBtnController(g),m=c.fetchModel({id:arg}),before=row.val;
  c.buyItem(m,{});return row.val>before;
 }
 if(['build_space','sell_space','toggle_space_building','change_space_active'].includes(kind)){
  const id=typeof arg==='string'?arg:arg.building,row=g.space.getBuilding(id),c=new s.classes.ui.space.PlanetBuildingBtnController(g),m=c.fetchModel({id});
  if(kind==='sell_space'){
   if(!row.val||arg.amount?.count===0)return false;
   return c.sellInternal(m,arg.amount==='all'?0:Math.max(0,row.val-arg.amount.count),true)>0;
  }
  if(kind==='toggle_space_building'){
   if(!row.togglable||!row.val)return false;
   c[row.on?'offAll':'onAll'](m);return true;
  }
  if(kind==='change_space_active'){
   if(!row.togglable||!row.val||!arg.delta)return false;
   c[arg.delta<0?'off':'on'](m,Math.abs(arg.delta));return true;
  }
  if(!g.science.get('rocketry').researched||!row.unlocked||arg.amount?.count===0)return false;
  const before=row.val,oldConfirm=g.ui.confirm,oldNoConfirm=g.opts.noConfirm,oldBatch=g.opts.batchSize;
  g.ui.confirm=(_title,_text,yes)=>yes();g.opts.noConfirm=true;
  try{if(arg.amount==='all')c.buyItemAll(m,{});else{g.opts.batchSize=arg.amount.count;c.buyItem(m,arg.amount.count>1?{ctrlKey:true}:{});}}
  finally{g.ui.confirm=oldConfirm;g.opts.noConfirm=oldNoConfirm;g.opts.batchSize=oldBatch;}
  return row.val>before;
 }
 return commonAction(g,s,op);
}
const definitions=[
 {name:'space_requires_rocketry',setup:{resources},steps:[{op:{launch_mission:'orbitalLaunch'},succeeds:false}]},
 {name:'orbital_launch_and_zero_day_cath',setup:base,steps:[{op:{launch_mission:'orbitalLaunch'}},{op:{launch_mission:'orbitalLaunch'},succeeds:false},{ticks:1},{op:{launch_mission:'orbitalLaunch'},succeeds:false},{ticks:11}]},
 {name:'mission_chain_and_rorschach',setup:base,steps:['orbitalLaunch','moonMission','duneMission','piscineMission','heliosMission','terminusMission','kairoMission','rorschachMission','yarnMission','umbraMission','charonMission','centaurusSystemMission','furthestRingMission'].flatMap(id=>[{op:{launch_mission:id}},{ticks:1}])},
 {name:'mission_locked',setup:base,steps:[{op:{launch_mission:'furthestRingMission'},succeeds:false}]},
 {name:'mission_insufficient_resources',setup:{techs:['rocketry']},steps:[{op:{launch_mission:'orbitalLaunch'},succeeds:false}]},
 {name:'black_sky_launch_without_starcharts',setup:{...base,challenges:['blackSky'],resources:{...resources,starchart:0}},steps:[{op:{launch_mission:'orbitalLaunch'}},{ticks:1},{op:{build_space:{building:'sattelite',amount:{count:1}}}},{ticks:11}]},
 {name:'moon_travel_below_zero_then_arrive',setup:base,prepare:g=>{g.space.getProgram('moonMission').val=1;Object.assign(g.space.getPlanet('moon'),{unlocked:true,routeDays:.05});},steps:[{ticks:1},{ticks:1},{ticks:11}]},
 {name:'moon_mission_natural_travel',setup:base,steps:[{op:{launch_mission:'orbitalLaunch'}},{ticks:1},{op:{launch_mission:'moonMission'}},{ticks:300},{ticks:1},{ticks:1}]},
 {name:'travel_speed_upgrade',setup:{...base,upgrades:['amDrive']},prepare:g=>{g.space.getProgram('moonMission').val=1;Object.assign(g.space.getPlanet('moon'),{unlocked:true,routeDays:5});},steps:[{ticks:1},{ticks:1},{ticks:1}]},
 {name:'planet_unlocks_respect_required_technologies',setup:{techs:['rocketry'],resources},prepare:g=>{for(const p of g.space.planets){p.unlocked=p.reached=true;p.routeDays=0;}},steps:[{ticks:1},{ticks:11}]},
 {name:'building_not_unlocked',setup:base,steps:[{op:{build_space:{building:'sunlifter',amount:{count:1}}},succeeds:false}]},
 {name:'non_housing_build_all_prices_and_single_callback',setup:base,prepare:allPlanets,steps:[{op:{build_space:{building:'sattelite',amount:'all'}}},{ticks:1},{op:{sell_space:{building:'sattelite',amount:'all'}}},{ticks:1}]},
 {name:'space_elevator_oil_discount_limit',setup:base,prepare:g=>{allPlanets(g);owned(g,'spaceElevator',100);finish(g);},steps:[{op:{launch_mission:'orbitalLaunch'}},{op:{build_space:{building:'moonBase',amount:{count:3}}}},{ticks:11}]},
 {name:'build_all_confirmation_in_iron_will',setup:base,prepare:allPlanets,steps:[{op:{build_space:{building:'spaceStation',amount:'all'}}},{ticks:1}]},
 {name:'terraforming_bulk_confirmation',setup:base,prepare:allPlanets,steps:[{op:{build_space:{building:'terraformingStation',amount:{count:3}}}},{ticks:1}]},
 {name:'stopped_satellites_stay_stopped_when_building',setup:base,prepare:g=>{allPlanets(g);owned(g,'sattelite',2,0);finish(g);},steps:[{op:{build_space:{building:'sattelite',amount:{count:2}}}},{ticks:1},{op:{toggle_space_building:'sattelite'}},{ticks:11}]},
 {name:'solar_satellites_reject_manual_switch',setup:{...base,upgrades:['solarSatellites']},prepare:g=>{allPlanets(g);owned(g,'sattelite',2);finish(g);},steps:[{op:{toggle_space_building:'sattelite'},succeeds:false},{op:{change_space_active:{building:'sattelite',delta:-1}},succeeds:false},{op:{build_space:{building:'sattelite',amount:{count:2}}}},{ticks:11}]},
 {name:'space_storage_and_ai_bases',setup:{...base,buildings:{aiCore:10},upgrades:['aiBases','amBases','spaceManufacturing','solarSatellites']},prepare:allPlanets,steps:[{op:{build_space:{building:'moonBase',amount:{count:3}}}},{op:{build_space:{building:'cryostation',amount:{count:2}}}},{ticks:11},{op:{sell_space:{building:'moonBase',amount:'all'}}},{ticks:1}]},
 {name:'hydroponics_count_change_and_terraforming_cache',setup:base,prepare:g=>{allPlanets(g);g.ironWill=false;},steps:[{op:{build_space:{building:'hydroponics',amount:{count:100}}}},{op:{build_space:{building:'terraformingStation',amount:{count:10}}}},{ticks:1},{ticks:5},{op:{sell_space:{building:'hydroponics',amount:'all'}}},{ticks:1}]},
 {name:'moon_outpost_zero_uranium',setup:{...base,resources:{...resources,uranium:0}},prepare:g=>{allPlanets(g);owned(g,'moonOutpost',10);finish(g);},steps:[{ticks:1},{ticks:5}]},
 {name:'moon_outpost_partial_uranium',setup:{...base,resources:{...resources,uranium:.7}},prepare:g=>{allPlanets(g);owned(g,'moonOutpost',10);finish(g);},steps:[{ticks:1},{ticks:5}]},
 {name:'paradox_stops_flow_but_not_entangler_events',setup:{...base,resources:{...resources,uranium:.7,gflops:2,hashrates:0},calendar:{day:-2}},prepare:g=>{allPlanets(g);owned(g,'moonOutpost',10);owned(g,'entangler',1);finish(g);},steps:[{ticks:1},{ticks:5},{ticks:20}]},
 {name:'moon_outpost_disabled',setup:base,prepare:g=>{allPlanets(g);owned(g,'moonOutpost',10,0);finish(g);},steps:[{ticks:1},{op:{change_space_active:{building:'moonOutpost',delta:3}}},{ticks:5},{op:{change_space_active:{building:'moonOutpost',delta:-100}}},{ticks:1}]},
 {name:'hash_generation_and_lagging_threshold',setup:{...base,resources:{...resources,gflops:20000,hashrates:1599.95}},prepare:g=>{allPlanets(g);owned(g,'entangler',1);finish(g);},steps:[{ticks:1},{ticks:1},{ticks:11},{op:{toggle_space_building:'entangler'}},{ticks:1}]},
 {name:'hash_level_without_entanglers',setup:{...base,resources:{...resources,hashrates:10000}},steps:[{ticks:1},{ticks:1}]},
 {name:'hash_fractional_stock',setup:{...base,resources:{...resources,gflops:.03,hashrates:0}},prepare:g=>{allPlanets(g);owned(g,'entangler',10);finish(g);},steps:[{ticks:1},{ticks:11}]},
 {name:'space_fast_forward_delays_arrival_and_hash_cache',setup:{...base,resources:{...resources,gflops:20,hashrates:0}},prepare:g=>{owned(g,'entangler',10);g.space.getProgram('moonMission').val=1;Object.assign(g.space.getPlanet('moon'),{unlocked:true,routeDays:10});finish(g);},steps:[{op:{fast_forward:15}},{ticks:1},{ticks:1}]},
 {name:'beacon_capacity_and_hash_boost',setup:{...base,upgrades:['relicStation'],ziggurat:{blackPyramid:3},transcendence:{blackNexus:5},resources:{...resources,hashrates:10000}},prepare:g=>{allPlanets(g);owned(g,'entangler',1);owned(g,'spaceBeacon',3);owned(g,'containmentChamber',30);finish(g);g.calendar.day=.9;},steps:[{ticks:1},{ticks:10},{op:{build_space:{building:'containmentChamber',amount:{count:30}}}},{ticks:10}]},
 {name:'yearly_antimatter_shortage',setup:{...base,resources:{...resources,antimatter:0},calendar:{year:4,season:3,day:99.9}},prepare:g=>{allPlanets(g);owned(g,'sunlifter',3);owned(g,'containmentChamber',2);finish(g);},steps:[{ticks:1},{ticks:11}]},
 {name:'yearly_antimatter_sufficient_power',setup:{...base,resources:{...resources,antimatter:0},calendar:{year:4,season:3,day:99.9}},prepare:g=>{allPlanets(g);owned(g,'sunlifter',3);owned(g,'containmentChamber',1);finish(g);},steps:[{ticks:1},{ticks:11}]},
 {name:'yearly_cycle_uses_cached_energy_balance',setup:{...base,perks:['numerology'],resources:{...resources,antimatter:0},calendar:{year:4,season:3,day:99.9,cycle:2,cycleYear:4}},prepare:g=>{allPlanets(g);owned(g,'sunlifter',3);owned(g,'containmentChamber',2);finish(g);},steps:[{ticks:1},{ticks:1},{ticks:11}]},
];
for(const building of catalog.space.filter(row=>!disabled.has(row.name)))definitions.push({name:`construct_switch_sell_${building.name}`,setup:base,prepare:g=>{allPlanets(g);g.ironWill=false;},steps:[{op:{build_space:{building:building.name,amount:{count:2}}}},{ticks:1},{op:{change_space_active:{building:building.name,delta:-1}},succeeds:!!building.togglable},{op:{sell_space:{building:building.name,amount:'all'}}},{ticks:1}]});
for(const [building,count]of [['moonBase',25],['sattelite',50],['researchVessel',10],['planetCracker',25],['containmentChamber',100],['spaceElevator',100]])definitions.push({name:`exact_price_${building}_${count}`,setup:base,prepare:(g,s)=>{allPlanets(g);g.ironWill=false;owned(g,building,count);finish(g);const c=new s.classes.ui.space.PlanetBuildingBtnController(g);for(const price of c.getPrices(c.fetchModel({id:building})))g.resPool.get(price.name).value=price.val;},steps:[{op:{build_space:{building,amount:{count:1}}}},{ticks:1}]});
for(let cycle=0;cycle<10;cycle++)definitions.push({name:`cycle_festival_${cycle}`,setup:{...base,perks:['numerology','numeromancy'],calendar:{cycle,festivalDays:100},buildings:{field:100,mine:10,smelter:10,factory:10},upgrades:['spaceManufacturing']},prepare:g=>{allPlanets(g);for(const id of ['hydrofracturer','hydroponics','researchVessel','planetCracker','sunlifter','moonOutpost','spaceBeacon'])owned(g,id,10);finish(g);},steps:[{ticks:1},{ticks:5},{ticks:11}]});
function snapshot(g,s,draws){const state=native(g);return {draws,space:state.space,missions:state.items.missions,buildings:state.items.space,planets:state.items.planets,resources:state.resources,energy:state.energy,calendar:state.calendar,statistics:state.statistics,achievements:state.achievements,queue:state.queue,iron_will:state.iron_will,policies:state.items.policies,upgrades:state.items.upgrades,village_housing:state.village.housing_limit,space_prices:catalog.space.map(row=>{const c=new s.classes.ui.space.PlanetBuildingBtnController(g);return c.getPrices(c.fetchModel({id:row.name})).map(({name,val})=>({name,val}));}),mission_prices:catalog.missions.map(row=>{const c=new s.com.nuclearunicorn.game.ui.SpaceProgramBtnController(g);return c.getPrices(c.fetchModel({id:row.name})).map(({name,val})=>({name,val}));})};}
const scenarios=[];
for(const test of definitions){
 const {game:g,sandbox:s}=reference();s.dojo.Deferred=class{callback(){}};seed(g,test.setup);test.prepare?.(g,s);let draws=0;s.Math.random=()=>{draws++;return .5;};g.rand=ratio=>Math.floor(s.Math.random()*ratio);
 const scenario={name:test.name,initial:native(g),steps:[]};
 for(const step of test.steps){if(step.ticks!==undefined)for(let i=0;i<step.ticks;i++)g.tick();else assert.equal(perform(g,s,step.op),step.succeeds??true,`${test.name} ${JSON.stringify(step.op)}`);scenario.steps.push({...step,expected:snapshot(g,s,draws)});}
 scenarios.push(scenario);
}
const hashQueries=(()=>{
 const {game:g}=reference(),initial=native(g),cases=[];
 const stocks=[0,1,999.999,1000,1000.001,Number.MAX_VALUE];
 for(const level of [1,2,3,4,5,10,25,50,100,500,1000,1494]){
  const threshold=1000*Math.pow(1.6,level);
  for(const ratio of [1-1e-12,1,1+1e-12])stocks.push(threshold*ratio);
 }
 for(const accumulated of stocks)for(const previous of [0,1,4,1000,1494]){
  g.resPool.get('hashrates').value=accumulated;g.space.getBuilding('entangler').effects.hashRateLevel=previous;g.space.update();
  cases.push({accumulated,previous,expected:native(g).space.hashing});
 }
 return {initial,cases};
})();
const file=path.join(root,'crates/kitten-core/tests/fixtures/space-runtime-alpha-r3.json'),data=JSON.stringify({scenarios,hash_queries:hashQueries},null,2)+'\n';
if(process.argv.includes('--check'))assert.equal(fs.readFileSync(file,'utf8'),data);else fs.writeFileSync(file,data);
console.log(`${scenarios.length} Space runtime scenarios and ${hashQueries.cases.length} hash threshold queries ${process.argv.includes('--check')?'verified':'generated'}.`);
