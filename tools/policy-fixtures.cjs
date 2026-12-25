const {reference,root}=require('./reference.cjs');
const {native,seed,catalog}=require('./reference-state.cjs');
const fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict');
const contexts=[
  {name:'opening'},
  {name:'settled',buildings:{hut:2,library:1}},
  {name:'monarchy_factory',buildings:{hut:4,factory:1},policies:['monarchy']},
  {name:'republic_factory',buildings:{hut:4,factory:1},policies:['republic']},
  {name:'autocracy_factory',buildings:{hut:4,factory:1},policies:['authocracy']},
  {name:'socialism_one_workshop',buildings:{workshop:1},policies:['socialism']},
  {name:'socialism_two_workshops',buildings:{workshop:2},policies:['socialism']},
  {name:'foreign_policy_astronomy',techs:['astronomy'],policies:['diplomacy']},
  {name:'isolationist_pacifism',techs:['astronomy'],policies:['isolationism'],challenges:['pacifism']},
  {name:'industrial_environment',techs:['industrialization'],policies:['stripMining']},
  {name:'ecology',techs:['ecology'],policies:['environmentalism']},
  {name:'cycle_year_four',calendar:{cycleYear:4}},
  {name:'storage_constrained',buildings:{hut:10,logHouse:30,mansion:10,barn:1},techs:['calendar','agriculture']},
  {name:'large_stocks',buildings:{hut:10,logHouse:30,mansion:10},resources:{wood:1e30,beam:1e30,titanium:1e30,slab:1e30,plate:1e30}},
];
const cases=[];
for(const setup of contexts) {
  const {game:g,sandbox}=reference();seed(g,setup);
  const initial=native(g);
  const expected=g.science.policies.map(policy=> {
    const can_unlock=!policy.evaluateLocks||!!policy.evaluateLocks(g);
    if(policy.calculateEffects)policy.calculateEffects(policy,g);
    const controller=new sandbox.classes.ui.PolicyBtnController(g);
    const model=controller.fetchModel({id:policy.name});
    return {policy:policy.name,can_unlock,effects:{...policy.effects},prices:controller.getPrices(model)};
  });
  cases.push({name:setup.name,initial,expected});
}
const filename=path.join(root,'crates/kitten-core/tests/fixtures/policies-alpha-r3.json');
const data=JSON.stringify({baseline:catalog.baseline,cases},null,2)+'\n';
if(process.argv.includes('--check'))assert.equal(fs.readFileSync(filename,'utf8'),data);else fs.writeFileSync(filename,data);
console.log(`${contexts.length} policy contexts / ${contexts.length*catalog.policies.length} policy queries ${process.argv.includes('--check')?'verified':'generated'}.`);
