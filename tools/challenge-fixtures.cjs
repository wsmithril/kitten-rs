const {reference,root}=require('./reference.cjs');
const {catalog,native,seed}=require('./reference-state.cjs');
const {action}=require('./reference-actions.cjs');
const fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict');
const priceBuildings=['field','hut','logHouse','mansion','warehouse','harbor','steamworks','calciner','unicornPasture','ziggurat','accelerator','chronosphere','reactor'];
const prices=(g,s)=>({
 buildings:priceBuildings.map(id=>{const row=g.bld.get(id),Controller=row.stages?s.classes.ui.btn.StagingBldBtnController:s.classes.ui.btn.BuildingBtnModernController,c=new Controller(g);return {id,prices:c.getPrices(c.fetchModel({building:id})).map(({name,val})=>({name,val}))};}),
 science:catalog.techs.map(({name})=>g.science.getPrices(g.science.get(name)).map(({name,val})=>({name,val}))),
 workshop:catalog.upgrades.map(({name})=>{const c=new s.com.nuclearunicorn.game.ui.UpgradeButtonController(g);return c.getPrices(c.fetchModel({id:name})).map(({name,val})=>({name,val}));}),
});
const effects=[];
for(const settled of [false,true]){
 const {game:g}=reference();seed(g,settled?{buildings:{hut:1,tradepost:100}}:{});
 const context={name:settled?'settled_tradeposts':'iron_will',initial:native(g),cases:[]};
 const provider=g.challenges.meta[0].provider;
 for(const challenge of g.challenges.challenges)for(const active of [false,true])for(const count of [0,1,4,10,25,60,100,1000]){
  Object.assign(challenge,{active,on:count,researched:count>0});
  challenge.calculateEffects?.(challenge,g);
  context.cases.push({challenge:challenge.name,active,count,effects:{...challenge.effects},contributions:Object.fromEntries(Object.keys(challenge.effects||{}).map(key=>[key,provider.getEffect(challenge,key)]))});
 }
 effects.push(context);
}
const priceCases=[];
for(const challenge of ['unicornTears','pacifism','blackSky','postApocalypse'])for(const count of [0,1,25,100])for(const owned of [0,1,30]){
 const {game:g,sandbox:s}=reference();
 seed(g,{challenges:[challenge],challenge_completions:{[challenge]:count},buildings:Object.fromEntries(priceBuildings.map(id=>[id,owned])),pollution:challenge==='postApocalypse'?1e16:0});
 g.updateCaches();
 priceCases.push({name:`${challenge}_${count}_owned_${owned}`,initial:native(g),expected:prices(g,s)});
}
for(const test of [
 {name:'post_apocalypse_field_threshold',setup:{challenges:['postApocalypse'],pollution:1e16,buildings:{field:85}},prepare:g=>{Object.assign(g.time.getVSU('usedCryochambers'),{val:3,on:3});}},
 {name:'post_apocalypse_field_exponent',setup:{challenges:['postApocalypse'],pollution:1e16,buildings:{field:120}},prepare:g=>{Object.assign(g.time.getVSU('usedCryochambers'),{val:3,on:3});}},
 {name:'unicorn_tears_large_prices',setup:{challenges:['unicornTears'],challenge_completions:{unicornTears:100},buildings:Object.fromEntries(priceBuildings.map(id=>[id,300]))}},
 {name:'unicorn_tears_scientist',setup:{challenges:['unicornTears'],challenge_completions:{unicornTears:5},buildings:{hut:1},techs:['civil'],kittens:1},prepare:g=>{const c=g.village.sim.kittens[0];c.trait=c.traits.find(t=>t.name==='scientist');g.village.makeLeader(c);}},
 {name:'unicorn_tears_upgraded_warehouse',setup:{challenges:['unicornTears'],challenge_completions:{unicornTears:5},buildings:{warehouse:10}},prepare:g=>{g.bld.get('warehouse').stage=1;g.calculateAllEffects();}},
]){
 const {game:g,sandbox:s}=reference();seed(g,test.setup);test.prepare?.(g);g.updateCaches();
 priceCases.push({name:test.name,initial:native(g),expected:prices(g,s)});
}
const base={techs:['calendar','agriculture'],buildings:{field:100,hut:3,library:2,tradepost:10},kittens:4,resources:{catnip:5000,wood:1e6,minerals:1e6,iron:1e6,gold:1000,science:1e6,blueprint:1e6}};
const definitions=[
 {name:'anarchy_completes_and_refreshes_laziness',setup:{...base,challenges:['anarchy'],buildings:{...base.buildings,aiCore:1}},steps:[{ticks:1},{ticks:11}]},
 {name:'atheism_first_attempt_has_zero_stacked_penalties',setup:{...base,challenges:['atheism']},steps:[{ticks:1},{ticks:11}]},
 {name:'atheism_repeated_capacity_penalties',setup:{...base,challenges:['atheism'],challenge_completions:{atheism:25}},steps:[{ticks:1},{ticks:11}]},
 {name:'winter_completes_on_helios',setup:{...base,challenges:['winterIsComing'],challenge_completions:{winterIsComing:10}},prepare:g=>{g.space.getPlanet('helios').reached=true;},steps:[{ticks:1},{ticks:11}]},
 {name:'energy_complete_with_space_buildings_disabled',setup:{...base,challenges:['energy'],buildings:{...base.buildings,pasture:1,aqueduct:1,steamworks:1,magneto:1,reactor:1},upgrades:['solarSatellites']},prepare:g=>{g.bld.get('pasture').stage=g.bld.get('aqueduct').stage=1;for(const id of ['sattelite','sunlifter','tectonic','hrHarvester'])Object.assign(g.space.getBuilding(id),{val:1,on:0});g.calculateAllEffects();},steps:[{ticks:1}]},
 {name:'energy_base_pasture_does_not_complete',setup:{...base,challenges:['energy'],buildings:{...base.buildings,pasture:1,aqueduct:1,steamworks:1,magneto:1,reactor:1},upgrades:['solarSatellites']},prepare:g=>{g.bld.get('aqueduct').stage=1;for(const id of ['sattelite','sunlifter','tectonic','hrHarvester'])Object.assign(g.space.getBuilding(id),{val:1,on:0});g.calculateAllEffects();},steps:[{ticks:1}]},
 {name:'black_sky_equal_beacons_does_not_complete',setup:{...base,challenges:['blackSky'],challenge_completions:{blackSky:2}},prepare:g=>{Object.assign(g.space.getBuilding('spaceBeacon'),{val:2,on:2});},steps:[{ticks:1}]},
 {name:'black_sky_more_beacons_completes',setup:{...base,challenges:['blackSky'],challenge_completions:{blackSky:2}},prepare:g=>{Object.assign(g.space.getBuilding('spaceBeacon'),{val:3,on:3});},steps:[{ticks:1}]},
 {name:'unicorn_tears_necrocorn_completes',setup:{...base,challenges:['unicornTears'],resources:{...base.resources,necrocorn:1}},steps:[{ticks:1},{ticks:11}]},
 {name:'post_apocalypse_completes_before_pollution_accumulation',setup:{...base,challenges:['postApocalypse'],pollution:0,buildings:{...base.buildings,smelter:1}},steps:[{ticks:1},{ticks:11}]},
 {name:'post_apocalypse_housing_penalty',setup:{...base,challenges:['postApocalypse'],pollution:1e16},steps:[{ticks:1},{ticks:11}]},
 {name:'unicorn_tears_overflow_daily',setup:{...base,challenges:['unicornTears'],resources:{...base.resources,unicorns:11.2,tears:5.5,alicorn:3.6},calendar:{day:0.9}},steps:[{ticks:1},{ticks:11}]},
 {name:'unicorn_tears_alicorn_stable_threshold',setup:{...base,challenges:['unicornTears'],resources:{...base.resources,alicorn:15}},steps:[{ticks:1}]},
 {name:'pacifism_tradepost_refresh',setup:{...base,challenge_completions:{pacifism:5}},steps:[{action:{build:'tradepost'}},{ticks:11}]},
 {name:'pacifism_first_steamworks',setup:{...base,challenges:['pacifism'],challenge_completions:{pacifism:10},buildings:{...base.buildings,steamworks:0},resources:{...base.resources,steel:1e6,gear:1e6,plate:1e6}},steps:[{action:{build:'steamworks'}},{ticks:11}]},
 {name:'unicorn_tears_temporary_price_not_refunded',setup:{...base,challenges:['unicornTears'],buildings:{...base.buildings,warehouse:3,harbor:3},resources:{...base.resources,unicorns:0,tears:0}},steps:[{action:{sell:'warehouse'}},{action:{sell:'harbor'}},{ticks:1}]},
 {name:'hunter_history_survives_unassignment',setup:{...base,techs:['calendar','agriculture','archery']},steps:[{action:{assign:'hunter'}},{action:{unassign:'hunter'}},{ticks:1}]},
];
for(const active of [false,true])for(const count of [0,1,25])for(const season of [0,3])for(const draw of [.1,.2,.9])definitions.push({name:`winter_${active}_${count}_season_${season}_draw_${draw}`,draw,setup:{...base,challenges:active?['winterIsComing']:[],challenge_completions:{winterIsComing:count},calendar:{year:4,season,day:99.9,weather:'cold'}},steps:[{ticks:1},{ticks:11}]});
function snapshot(g){const state=native(g);return {challenges:state.challenges,progress:state.items.challenges,resources:state.resources,achievements:state.achievements,had_hunters:state.village.had_hunters,pollution:state.pollution,policies:state.items.policies,upgrades:state.items.upgrades,season:g.calendar.getCurSeason().name,weather:g.calendar.weather,happiness:state.village.happiness};}
const scenarios=[];
for(const test of definitions){
 const{game:g,sandbox:s}=reference();seed(g,test.setup);test.prepare?.(g);const draw=test.draw??.5;s.Math.random=()=>draw;g.rand=ratio=>Math.floor(draw*ratio);
 const scenario={name:test.name,draw,initial:native(g),steps:[]};
 for(const step of test.steps){if(step.ticks!==undefined)for(let i=0;i<step.ticks;i++)g.tick();else assert.equal(action(g,s,step.action),true,`${test.name} ${JSON.stringify(step.action)}`);scenario.steps.push({...step,expected:snapshot(g)});}
 scenarios.push(scenario);
}
const file=path.join(root,'crates/kitten-core/tests/fixtures/challenges-alpha-r3.json'),data=JSON.stringify({effects,prices:priceCases,scenarios},null,2)+'\n';
if(process.argv.includes('--check'))assert.equal(fs.readFileSync(file,'utf8'),data);else fs.writeFileSync(file,data);
console.log(`${effects.reduce((sum,row)=>sum+row.cases.length,0)} challenge effect queries, ${priceCases.length} price contexts and ${scenarios.length} runtime scenarios ${process.argv.includes('--check')?'verified':'generated'}.`);
