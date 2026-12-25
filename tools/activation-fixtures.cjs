const {reference,root}=require('./reference.cjs');
const {native,seed,catalog}=require('./reference-state.cjs');
const fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict');
const advanced={techs:catalog.techs.map(row=>row.name),upgrades:catalog.upgrades.map(row=>row.name),resources:{catnip:1e6,wood:1e6,minerals:1e6,coal:1e6,iron:1e6,titanium:1e6,uranium:1e6,oil:1e6,spice:1e6,ivory:1e6,alicorn:1e6}};
function model(g,s,id){const row=g.bld.get(id),c=new (row.stages?s.classes.ui.btn.StagingBldBtnController:s.classes.ui.btn.BuildingBtnModernController)(g);return [c,c.fetchModel({building:id})];}
function prepare(g,id,count,active=count,stage=0){const row=g.bld.get(id);Object.assign(row,{val:count,on:active,unlocked:true});if(row.stages)row.stage=stage;g.calculateAllEffects();g.village.updateResourceProduction();g.updateCaches();}
function perform(g,s,op){
 const {building,change}=op.change_building_active,[c,m]=model(g,s,building);
 if(!m.metadata.togglable)return false;
 const [kind,amount]=typeof change==='string'?[change]:Object.entries(change)[0];
 if((kind==='increase'||kind==='decrease')&&amount===0)return false;
 if(kind==='increase')c.on(m,amount);else if(kind==='decrease')c.off(m,amount);else if(kind==='enable_all')c.onAll(m);else c.offAll(m);
 return true;
}
const op=(building,change)=>({change_building_active:{building,change}});
const partial=['biolab','mine','quarry','smelter','calciner','magneto','oilWell','factory','reactor','accelerator','mint','brewery','ivoryTemple','warehouse'];
const definitions=[];
for(const building of partial){
 const stage=building==='warehouse'?1:0;
 definitions.push({name:`${building}_all_and_partial_endpoints`,setup:advanced,prepare:g=>prepare(g,building,30,30,stage),steps:[{op:op(building,{decrease:1})},{op:op(building,{decrease:25})},{op:op(building,{decrease:25})},{op:op(building,{decrease:1})},{op:op(building,'disable_all')},{op:op(building,{increase:1})},{op:op(building,{increase:25})},{op:op(building,{increase:25})},{op:op(building,{increase:1})},{op:op(building,'enable_all')},{op:op(building,'disable_all')},{op:op(building,'enable_all')},{op:op(building,{increase:0}),succeeds:false},{op:op(building,{decrease:0}),succeeds:false}]});
 definitions.push({name:`${building}_zero_count_partial_callbacks`,setup:advanced,prepare:g=>prepare(g,building,0,0,stage),steps:[{op:op(building,{decrease:1})},{op:op(building,'disable_all')},{op:op(building,{increase:25})},{op:op(building,'enable_all')}]});
}
for(const [building,without]of [['mine','ecology'],['quarry','ecology'],['oilWell','pumpjack'],['biolab','biofuel']])definitions.push({name:`${building}_dynamic_capability_unavailable`,setup:{...advanced,techs:advanced.techs.filter(id=>id!==without),upgrades:advanced.upgrades.filter(id=>id!==without)},prepare:g=>prepare(g,building,30),steps:[{op:op(building,{increase:1}),succeeds:false},{op:op(building,{decrease:25}),succeeds:false},{op:op(building,'disable_all'),succeeds:false}]});
for(const building of ['steamworks','aiCore','chronosphere','field','library','pasture','aqueduct','amphitheatre'])definitions.push({name:`${building}_has_no_partial_controls`,setup:advanced,prepare:g=>prepare(g,building,30,30,g.bld.get(building).stages?1:0),steps:[{op:op(building,{decrease:1}),succeeds:false},{op:op(building,'disable_all'),succeeds:false}]});
for(const building of ['smelter','calciner','reactor','brewery','biolab','ivoryTemple'])definitions.push({name:`${building}_starved_callbacks_and_flow`,setup:{...advanced,resources:{catnip:.1,wood:.1,minerals:.1,coal:0,iron:0,titanium:0,uranium:0,oil:0,spice:0,ivory:0,alicorn:0}},prepare:g=>prepare(g,building,30),steps:[{ticks:1},{op:op(building,'enable_all')},{op:op(building,{increase:1})},{op:op(building,{decrease:25})},{ticks:1},{op:op(building,'disable_all')},{op:op(building,'disable_all')},{op:op(building,{decrease:1})},{op:op(building,{increase:1})},{ticks:1},{op:op(building,'enable_all')},{ticks:11}]});
definitions.push({name:'warehouse_stage_effects_drive_energy_and_space_storage',setup:{...advanced,upgrades:[...advanced.upgrades,'freightfulExchange']},prepare:g=>{for(const id of ['moonBase','planetCracker','cryostation'])Object.assign(g.space.getBuilding(id),{val:5,on:5,unlocked:true});prepare(g,'warehouse',30,30,1);},steps:[{op:op('warehouse',{decrease:25})},{op:op('warehouse',{increase:5})},{op:op('warehouse',{increase:1})},{op:op('warehouse','disable_all')},{op:op('warehouse',{decrease:25})},{op:op('warehouse','enable_all')},{ticks:1}]});
definitions.push({name:'paradox_keeps_resources_during_activation_and_flow',setup:{...advanced,calendar:{day:-2}},prepare:g=>prepare(g,'smelter',30),steps:[{ticks:1},{op:op('smelter',{decrease:25})},{ticks:1},{op:op('smelter',{increase:25})},{ticks:11}]});
definitions.push({name:'ivory_temple_whispers_automation_and_action_cache',setup:advanced,prepare:g=>{g.workshop.getZebraUpgrade('whispers').researched=true;prepare(g,'ivoryTemple',30,0);},steps:[{op:op('ivoryTemple','disable_all')},{op:op('ivoryTemple',{decrease:1})},{op:op('ivoryTemple',{increase:1})},{ticks:1},{op:op('ivoryTemple',{decrease:1})},{op:op('ivoryTemple',{increase:25})},{ticks:1},{op:op('ivoryTemple','disable_all')},{op:op('ivoryTemple','enable_all')},{ticks:1}]});
function snapshot(g,s){const n=native(g);return {buildings:n.buildings.map(({conversion,...row})=>row),resources:n.resources,energy:n.energy,pollution:n.pollution,space:n.space,space_buildings:n.items.space,chronoforge:n.items.chronoforge,void_space:n.items.void_space,policies:n.items.policies,queue:n.queue,global_effects:Object.fromEntries(Object.entries(n.effects).filter(([,value])=>value!==0)),undo_ticks:g.undoChange?.ttl||0,capabilities:catalog.buildings.map(row=>{const[,m]=model(g,s,row.name);return {partial:!!m.metadata.togglable,on_off:!!m.metadata.togglableOnOff};})};}
const scenarios=[];
for(const test of definitions){
 const {game:g,sandbox:s}=reference();seed(g,test.setup);test.prepare?.(g);
 let draws=0;s.Math.random=()=>{draws++;return .5;};g.rand=ratio=>Math.floor(s.Math.random()*ratio);
 const scenario={name:test.name,initial:native(g),steps:[]};
 for(const step of test.steps){if(step.ticks!==undefined)for(let i=0;i<step.ticks;i++)g.tick();else assert.equal(perform(g,s,step.op),step.succeeds??true,`${test.name} ${JSON.stringify(step.op)}`);scenario.steps.push({...step,expected:snapshot(g,s),draws_consumed:draws});}
 scenarios.push(scenario);
}
const file=path.join(root,'crates/kitten-core/tests/fixtures/activation-alpha-r3.json'),data=JSON.stringify({scenarios},null,2)+'\n';
if(process.argv.includes('--check'))assert.equal(fs.readFileSync(file,'utf8'),data);else fs.writeFileSync(file,data);
console.log(`${scenarios.length} Bonfire activation scenarios ${process.argv.includes('--check')?'verified':'generated'}.`);
