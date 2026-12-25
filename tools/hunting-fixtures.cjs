const {reference,root}=require('./reference.cjs');
const {action}=require('./reference-actions.cjs');
const {catalog,native,seed}=require('./reference-state.cjs');
const fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict');
const hunt=amount=>({hunt:typeof amount==='number'?{squads:amount}:amount});
const base={techs:['archery'],resources:{manpower:10000}};
const definitions=[
  {name:'archery_required',setup:{resources:{manpower:10000}},steps:[{action:hunt(1),succeeds:false}]},
  {name:'pacifism_blocks_hunting',setup:{...base,challenges:['pacifism']},steps:[{action:hunt(1),succeeds:false},{action:hunt('all'),succeeds:false}]},
  {name:'insufficient_catpower',setup:{...base,resources:{manpower:99.99}},steps:[{action:hunt(1),succeeds:false},{action:hunt('all'),succeeds:false}]},
  {name:'single_and_zero_hunts',setup:base,steps:[{action:hunt(0),succeeds:false},{action:hunt(1)},{action:hunt(1)}]},
  {name:'fractional_batches_and_clamping',setup:{...base,resources:{manpower:5777}},steps:[{action:hunt('fifth')},{action:hunt('half')},{action:hunt(100)},{action:hunt(1),succeeds:false}]},
  {name:'bloodstone_first_and_later',setup:{...base,resources:{manpower:500000,zebras:10}},steps:[{action:hunt(10)},{action:hunt(100)},{action:hunt('all')}]},
  {name:'bloodstone_existing',setup:{...base,resources:{manpower:10000,zebras:10,bloodstone:1}},steps:[{action:hunt('all')}]},
  {name:'gold_ore_iron_will',setup:{...base,upgrades:['goldOre']},steps:[{action:hunt(1)},{action:hunt('all')}]},
  {name:'gold_ore_settled',setup:{...base,buildings:{hut:1},upgrades:['goldOre']},steps:[{action:hunt('all')}]},
  {name:'upgrades_and_policy_discount',setup:{...base,upgrades:['bolas','huntingArmor','steelArmor','alloyArmor','nanosuits'],policies:['rationing','dragonRelationsDynamicists','griffinRelationsScouts'],resources:{manpower:9099}},steps:[{action:hunt(1)},{action:hunt('fifth')},{action:hunt('all')}]},
  {name:'alicornmancy_without_pastures',setup:{...base,perks:['alicornmancy']},steps:[{action:hunt('all')}]},
  {name:'alicornmancy_with_pastures',setup:{...base,perks:['alicornmancy'],buildings:{unicornPasture:1}},steps:[{action:hunt('all')}]},
  {name:'manager_monarchy_burned_paragon',setup:{...base,buildings:{hut:1},kittens:1,techs:['archery','civil'],policies:['monarchy'],resources:{manpower:10000,burnedParagon:1000}},prepare(g){const cat=g.village.sim.kittens[0];cat.trait=cat.traits.find(t=>t.name==='manager');g.village.makeLeader(cat);},steps:[{action:hunt(1)},{action:hunt('all')}]},
  {name:'storage_caps_preserve_overflow',setup:{...base,resources:{manpower:1000,furs:900,ivory:900}},steps:[{action:hunt('all')}]},
  {name:'unlock_pacifism_single_batch',setup:{...base,resources:{manpower:100000}},steps:[{action:hunt(999)},{action:hunt('all')}]},
  {name:'unlock_pacifism_thousand_batch',setup:{...base,resources:{manpower:100000}},steps:[{action:hunt('all')}]},
];
for(const count of [99,100,101,474,475,476,999,1000,10000])definitions.push({name:`gaussian_threshold_${count}`,setup:{...base,resources:{manpower:count*100}},steps:[{action:hunt('all')}]});
const scenarios=[];
for(const definition of definitions)for(const draws of [[0.5],[0.01],[0.9],[0,0.03,0.45,0.99,0.25,0.05,0.7,0.001]]) {
  const {game:g,sandbox:s}=reference();seed(g,definition.setup);definition.prepare?.(g);
  let consumed=0;s.Math.random=()=>draws[consumed++%draws.length];
  const scenario={name:`${definition.name}_${draws.join('_')}`,initial:native(g),draws,steps:[]};
  for(const step of definition.steps){
    assert.equal(action(g,s,step.action),step.succeeds??true,scenario.name);
    scenario.steps.push({...step,consumed,amounts:catalog.resources.map(row=>g.resPool.get(row.name).value),pacifism_unlocked:g.challenges.getChallenge('pacifism').unlocked});
  }
  scenarios.push(scenario);
}
const file=path.join(root,'crates/kitten-core/tests/fixtures/hunting-alpha-r3.json');
const data=JSON.stringify({scenarios},null,2)+'\n';
if(process.argv.includes('--check'))assert.equal(fs.readFileSync(file,'utf8'),data);else fs.writeFileSync(file,data);
console.log(`${scenarios.length} hunting scenarios ${process.argv.includes('--check')?'verified':'generated'}.`);
