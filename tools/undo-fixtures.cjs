const {reference,root}=require('./reference.cjs');
const {native,seed,catalog}=require('./reference-state.cjs');
const {action:commonAction}=require('./reference-actions.cjs');
const fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict');
const rich=Object.fromEntries(catalog.resources.map(row=>[row.name,1e9]));
Object.assign(rich,{kittens:0,zebras:0,karma:1e9,paragon:0,burnedParagon:0,gflops:0,hashrates:0,sorrow:1e9,temporalFlux:1e9});
const normal={resources:rich,buildings:{ziggurat:3,temple:2,field:100},religion:{faith:1e12,faithRatio:1e8,transcendenceTier:10}};
const count=n=>({count:n});
function controller(g,s,kind,id){
 if(kind==='build_space'||kind==='sell_space')return [new s.classes.ui.space.PlanetBuildingBtnController(g),{id}];
 if(kind==='build_time')return [new (id.chronoforge?s.classes.ui.time.ChronoforgeBtnController:s.classes.ui.time.VoidSpaceBtnController)(g),{id:id.chronoforge||id.void_space}];
 if(kind==='sell_religious')return [new s.com.nuclearunicorn.game.ui.ReligionBtnController(g),{id}];
 const row=g.bld.get(id);return [new (row.stages?s.classes.ui.btn.StagingBldBtnController:s.classes.ui.btn.BuildingBtnModernController)(g),{building:id}];
}
function perform(g,s,op){
 const [kind,arg]=typeof op==='string'?[op]:Object.entries(op)[0];
 if(kind==='undo'){g.undo();return true;}
 if(kind==='gather_many'){for(let i=0;i<arg;i++)g.bld.gatherCatnip();return true;}
 if(kind==='spend'){g.resPool.addResEvent(arg.resource,-arg.amount);return true;}
 if(kind==='set_resource'){g.resPool.get(arg.resource).value=arg.amount;return true;}
 if(kind==='clear_worship'){g.religion.faith=0;return true;}
 if(kind==='clear_epiphany'){g.religion.faithRatio=0;return true;}
 if(kind==='fracture'){g.religion.getPact('fractured').val=g.religion.getPact('fractured').on=1;return true;}
 if(['sell_batch','sell_space','sell_religious'].includes(kind)){
  const [c,props]=controller(g,s,kind,arg.building||arg.upgrade),m=c.fetchModel(props);
  const before=m.metadata.val;
  if(arg.amount==='all')c.sell({shiftKey:true},m);
  else {assert.equal(arg.amount.count,1);c.sell({},m);}
  return m.metadata.val<before;
 }
 if(kind==='build_space'||kind==='build_time'){
  const [c,props]=controller(g,s,kind,arg.building||arg.upgrade),m=c.fetchModel(props);
  const before=m.metadata.val;
  if(arg.amount==='all')c.buyItemAll(m,{});
  else {const old=g.opts.batchSize;g.opts.batchSize=arg.amount.count;try{c.buyItem(m,{ctrlKey:true});}finally{g.opts.batchSize=old;}}
  return m.metadata.val>before;
 }
 if(kind==='fix_cryochambers'){
  const c=new s.classes.ui.time.FixCryochamberBtnController(g),m=c.fetchModel({});
  const before=g.time.getVSU('cryochambers').val;
  const old=g.opts.batchSize;g.opts.batchSize=arg.count||10;
  try{c.buyItem(m,arg==='all'?{shiftKey:true}:{ctrlKey:true});}finally{g.opts.batchSize=old;}
  return g.time.getVSU('cryochambers').val>before;
 }
 return commonAction(g,s,op);
}
const buy=(kind,id,n=2)=>({buy_religious:{upgrade:{[kind]:id},amount:count(n)}});
const scenarios=[];
const definitions=[
 {name:'no_pending_undo',steps:[{op:'undo'}]},
 {name:'latest_record_replaces_previous',setup:{resources:{catnip:1000,wood:0}},steps:[{op:'refine'},{op:'refine'},{op:'undo'},{op:'undo'}]},
 {name:'non_reversible_action_keeps_previous',setup:{resources:{catnip:1000}},steps:[{op:'refine'},{op:'gather'},{op:'undo'}]},
 {name:'failed_action_keeps_previous',setup:{resources:{catnip:100}},steps:[{op:'refine'},{op:'refine',succeeds:false},{op:'undo'}]},
 {name:'ttl_paused_tick_expiration',setup:{resources:{catnip:1000}},steps:[{op:'refine'},{op:'toggle_pause'},{ticks:99},{op:'undo'},{op:'refine'},{ticks:100},{op:'undo'}]},
 {name:'ttl_unpaused_tick_expiration',setup:{resources:{catnip:1000}},steps:[{op:'refine'},{ticks:99},{op:'undo'},{op:'refine'},{ticks:100},{op:'undo'}]},
 {name:'refine_batch',setup:{resources:{catnip:100000}},steps:[{op:'refine_batch'},{op:'undo'}]},
 {name:'refine_advanced',setup:{resources:{catnip:100000},upgrades:['advancedRefinement']},steps:[{op:'refine_batch'},{op:'undo'}]},
 {name:'refine_insufficient_merchandise',setup:{resources:{catnip:1000}},steps:[{op:'refine'},{op:{spend:{resource:'wood',amount:1}}},{op:'undo'},{op:'undo'}]},
 {name:'refine_capped_actual_gain',setup:{resources:{catnip:1000,wood:199}},prepare:g=>{g.resPool.get('wood').maxValue=200;},steps:[{op:'refine_batch',succeeds:false},{op:'refine'},{op:'undo'}]},
 {name:'craft_beams',setup:{resources:{wood:1e6},buildings:{workshop:1},techs:['construction']},steps:[{op:{craft_batch:{craft:'beam',amount:'medium'}}},{op:'undo'}]},
 {name:'craft_missing_output',setup:{resources:{wood:1e6},buildings:{workshop:1},techs:['construction']},steps:[{op:{craft_batch:{craft:'beam',amount:'small'}}},{op:{set_resource:{resource:'beam',amount:0}}},{op:'undo'}]},
 {name:'praise_and_adore',setup:{...normal,religion_upgrades:{apocripha:1,transcendence:1}},steps:[{op:'praise'},{op:'undo'},{op:'adore'},{op:'undo'}]},
 {name:'praise_fails_with_missing_worship',setup:normal,steps:[{op:'praise'},{op:'clear_worship'},{op:'undo'}]},
 {name:'adore_fails_with_missing_epiphany',setup:{...normal,religion_upgrades:{apocripha:1}},steps:[{op:'adore'},{op:'clear_epiphany'},{op:'undo'}]},
 {name:'cryptotheology_purchase_keeps_previous',setup:{...normal,techs:['cryptotheology']},prepare:g=>{g.religion.getTU('blackObelisk').unlocked=true;},steps:[{op:'praise'},{op:buy('cryptotheology','blackObelisk')},{op:'undo'}]},
 {name:'sun_sale_undo',setup:{...normal,religion_upgrades:{transcendence:1,solarchant:10}},steps:[{op:{sell_religious:{upgrade:'solarchant',amount:'all'}}},{op:'undo'}]},
 {name:'sun_sale_undo_with_empty_balance',setup:{...normal,religion_upgrades:{transcendence:1,solarchant:10}},steps:[{op:{sell_religious:{upgrade:'solarchant',amount:'all'}}},{op:{set_resource:{resource:'faith',amount:0}}},{op:'undo'}]},
 {name:'stage_upgrade_sale_and_restore_order',setup:{resources:rich,buildings:{pasture:15},techs:['ecology']},steps:[{op:{set_stage:{building:'pasture',stage:1}}},{op:'undo'}]},
 {name:'stage_downgrade_empty',setup:{resources:rich,buildings:{pasture:0},techs:['ecology']},prepare:g=>{g.bld.get('pasture').stage=1;},steps:[{op:{set_stage:{building:'pasture',stage:0}}},{op:'undo'}]},
 {name:'building_all_off_restore_sale',setup:{resources:rich,buildings:{smelter:3}},prepare:g=>{g.bld.get('smelter').on=0;},steps:[{op:{sell_batch:{building:'smelter',amount:'all'}}},{op:'undo'}]},
 {name:'building_unrefundables',setup:{resources:rich,techs:['nuclearFission']},prepare:g=>{g.bld.get('reactor').unlocked=true;},steps:[{op:{build_batch:{building:'reactor',amount:count(3)}}},{op:'undo'}]},
 {name:'space_sale_and_restore',setup:{resources:rich,techs:['rocketry']},prepare:g=>{const row=g.space.getBuilding('moonBase');Object.assign(row,{unlocked:true,val:3,on:3});},steps:[{op:{sell_space:{building:'moonBase',amount:'all'}}},{op:'undo'}]},
 {name:'space_hydroponics_stale_count_callback',setup:{resources:rich,techs:['rocketry']},prepare:g=>{Object.assign(g.space.getBuilding('hydroponics'),{unlocked:true,val:3,on:3});},steps:[{op:{sell_space:{building:'hydroponics',amount:'all'}}},{op:'undo'}]},
 {name:'fix_cryochambers_keeps_cached_limit',setup:{resources:rich,upgrades:['chronoforge']},prepare:g=>{Object.assign(g.time.getVSU('usedCryochambers'),{val:3,on:3,unlocked:true});},steps:[{op:{fix_cryochambers:count(3)}},{op:'undo'},{ticks:1},{ticks:1},{ticks:10}]},
 {name:'negative_used_cannot_be_fixed_and_keeps_undo',setup:{resources:rich,upgrades:['chronoforge']},prepare:g=>{Object.assign(g.time.getVSU('usedCryochambers'),{val:-3,on:-3,unlocked:true});},steps:[{op:'refine'},{op:{fix_cryochambers:count(1)},succeeds:false},{op:'undo'}]},
 {name:'embassy',setup:{resources:rich,techs:['writing'],races:['lizards'],perks:['diplomacy']},steps:[{op:{build_embassy:{nation:'lizards',amount:count(5)}}},{op:'undo'}]},
 {name:'trade_and_non_random_penalty',setup:{resources:rich,races:['lizards']},steps:[{op:{trade:{race:'lizards',amount:count(10)}}},{op:'undo'},{op:{trade:{race:'lizards',amount:count(5)}}},{op:'undo'}]},
 {name:'trade_missing_merchandise',setup:{resources:rich,races:['lizards']},steps:[{op:{trade:{race:'lizards',amount:count(10)}}},{op:{set_resource:{resource:'wood',amount:0}}},{op:{set_resource:{resource:'beam',amount:0}}},{op:'undo'}]},
 {name:'trade_overcap_raw_merchandise_prevents_undo',setup:{resources:{...rich,wood:0,beam:0,scaffold:0},races:['lizards']},steps:[{op:{trade:{race:'lizards',amount:count(10)}}},{op:'undo'}]},
 {name:'negative_cryo_reserves_and_used_chambers',setup:{resources:rich,upgrades:['chronoforge'],perks:['adjustmentBureau']},prepare:g=>{Object.assign(g.time.getVSU('usedCryochambers'),{val:3,on:3,unlocked:true});g.challenges.reserves.reserveResources={wood:1};g.challenges.getChallenge('winterIsComing').pending=true;},steps:[{op:{fix_cryochambers:count(3)}},{op:'undo'},{op:{reset:'challenges'}},{op:{reset:'normal'}},{op:{gather_many:500}},...Array.from({length:5},()=>({op:'refine'})),{ticks:1},{op:{build_batch:{building:'hut',amount:count(1)}}},{ticks:1},{op:'claim_reserves'},{ticks:1},{ticks:10}]},
 {name:'acceleration_consumes_one_undo_tick_per_outer_tick',setup:{resources:{catnip:1000,temporalFlux:500}},prepare:g=>{g.time.isAccelerated=true;},steps:[{op:'refine'},{ticks:5},{op:'undo'}]},
];
for(const row of catalog.buildings){
 if(row.name==='stasisPod')continue;
 definitions.push({name:`build_${row.name}`,setup:{resources:rich,techs:catalog.techs.map(r=>r.name)},prepare:g=>{g.bld.get(row.name).unlocked=true;},steps:[{op:{build_batch:{building:row.name,amount:count(2)}}},{op:'undo'}]});
}
for(const row of catalog.space.filter(row=>!['navigationRelay','spaceShuttle'].includes(row.name)))definitions.push({name:`space_${row.name}`,setup:{resources:rich,techs:['rocketry']},prepare:g=>{g.space.getBuilding(row.name).unlocked=true;},steps:[{op:{build_space:{building:row.name,amount:count(2)}}},{op:'undo'}]});
for(const [kind,rows] of [['sun',catalog.religion],['ziggurat',catalog.ziggurat]])for(const row of rows)definitions.push({name:`${kind}_${row.name}`,setup:normal,prepare:g=>{if(kind==='ziggurat')g.religion.getZU(row.name).unlocked=true;},steps:[{op:buy(kind,row.name)},{op:'undo'}]});
for(const [kind,rows] of [['chronoforge',catalog.chronoforge],['void_space',catalog.void_space]])for(const row of rows.filter(row=>row.name!=='usedCryochambers'))definitions.push({name:`${kind}_${row.name}`,setup:{resources:rich,buildings:{chronosphere:3},upgrades:['chronoforge'],techs:['voidSpace']},prepare:g=>{const r=kind==='chronoforge'?g.time.getCFU(row.name):g.time.getVSU(row.name);r.unlocked=true;},steps:[{op:{build_time:{upgrade:{[kind]:row.name},amount:count(2)}}},{op:'undo'}]});
for(const row of catalog.pacts.filter(row=>!row.flags?.special&&!['payDebt','fractured'].includes(row.name)))for(const upfront of [false,true])definitions.push({name:`pact_${row.name}_${upfront}`,setup:{...normal,transcendence:{mausoleum:10},policies:upfront?['upfrontPayment']:[]},prepare:g=>{g.religion.getPact(row.name).unlocked=true;},steps:[{op:{sign_pact:{pact:row.name,amount:count(2)}}},{op:'undo'}]});
definitions.push({name:'pact_fractured',setup:{...normal,transcendence:{mausoleum:10}},prepare:g=>{g.religion.getPact('pactOfCleansing').unlocked=true;},steps:[{op:{sign_pact:{pact:'pactOfCleansing',amount:count(2)}}},{op:'fracture'},{op:'undo'}]});
for(const transform of ['unicorns','alicorns','time_crystals'])definitions.push({name:`transform_${transform}`,setup:{...normal,ziggurat:{blackPyramid:2}},steps:[{op:{religious_transform:{transform,amount:count(2)}}},{op:'undo'}]});
definitions.push({name:'refine_tears',setup:{...normal,resources:{...rich,sorrow:0},ziggurat:{blackPyramid:1}},steps:[{op:{refine_tears:2}},{op:'undo'}]});
function snapshot(g){const n=native(g);return {
 resources:n.resources.map(row=>({amount:row.amount,capacity:row.capacity,rate:row.rate})),
 buildings:n.buildings.map(({cached_count,...row})=>({...row,effects:Object.fromEntries(Object.entries(row.effects).filter(([,v])=>v!==0))})),items:n.items,effects:Object.fromEntries(Object.entries(n.effects).filter(([,v])=>v!==0)),energy:n.energy,religion:n.religion,diplomacy:n.diplomacy,
 time:n.time,space:n.space,statistics:n.statistics,iron_will:n.iron_will,queue:n.queue,challenges:n.challenges,run_origin:n.run_origin,housing:{base:n.village.base_housing_limit,sim:n.village.housing_limit},
 remaining_ticks:g.undoChange?.ttl||0,
};}
for(const noConfirm of [false,true])definitions.push({name:`sun_all_sale_confirmation_${noConfirm}`,setup:{...normal,religion_upgrades:{transcendence:1,solarchant:10}},noConfirm,steps:[{op:{sell_religious:{upgrade:'solarchant',amount:'all'}}},{op:'undo'}]});
for(const test of definitions){
 let {game:g,sandbox:s}=reference();seed(g,test.setup);test.prepare?.(g);
 g.opts.noConfirm=test.noConfirm??false;g.ui.confirm=(_title,_text,yes)=>yes();g.religionTab.visible=!!test.setup?.buildings?.ziggurat;
 g.updateCaches();let consumed=0;s.Math.random=()=>{consumed++;return .5;};g.rand=ratio=>Math.floor(s.Math.random()*ratio);
 const scenario={name:test.name,initial:native(g),steps:[]};
 for(const step of test.steps){
  if(step.ticks!==undefined)for(let i=0;i<step.ticks;i++)g.tick();
  else if(step.op?.reset){
   g.ui.confirm=(_title,_text,yes)=>yes();g.resetAutomatic=()=>g._resetInternal();
   if(step.op.reset==='normal')g.reset();else g.challenges.applyPending(false);
   const fresh=reference();fresh.sandbox.LCstorage['com.nuclearunicorn.kittengame.savedata']=s.LCstorage['com.nuclearunicorn.kittengame.savedata'];assert.equal(fresh.game.load(),true);
   g=fresh.game;s=fresh.sandbox;s.Math.random=()=>{consumed++;return .5;};g.rand=ratio=>Math.floor(s.Math.random()*ratio);
   g.ui.confirm=(_title,_text,yes)=>yes();
  }
  else assert.equal(perform(g,s,step.op),step.succeeds??true,`${test.name} ${JSON.stringify(step.op)}`);
  scenario.steps.push({...step,expected:snapshot(g),draws_consumed:consumed});
 }
 scenarios.push(scenario);
}
const file=path.join(root,'crates/kitten-core/tests/fixtures/undo-alpha-r3.json'),data=JSON.stringify({scenarios},null,2)+'\n';
if(process.argv.includes('--check'))assert.equal(fs.readFileSync(file,'utf8'),data);else fs.writeFileSync(file,data);
console.log(`${scenarios.length} Undo scenarios ${process.argv.includes('--check')?'verified':'generated'}.`);
