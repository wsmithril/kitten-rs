const {reference,root}=require('./reference.cjs');
const {native,seed,catalog}=require('./reference-state.cjs');
const fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict');
const contexts=[
  {name:'iron_will'}, {name:'settled',buildings:{hut:1}},
  {name:'unicorn_tears',challenges:['unicornTears']},
  {name:'freight_only',upgrades:['freightfulExchange']},
  {name:'physics_only',techs:['dimensionalPhysics']},
  {name:'freight_and_physics',upgrades:['freightfulExchange'],techs:['dimensionalPhysics']},
  {name:'chronoforge',upgrades:['chronoforge']},
  {name:'weapon_half',weapon:-0.5}, {name:'weapon_disabled',weapon:-1},
];
const cases=[];
for(const setup of contexts){
  const {game:g}=reference();seed(g,setup);
  if(setup.weapon!==undefined)g.globalEffectsCached.weaponEfficency=setup.weapon;
  const initial=native(g);
  const expected=g.workshop.upgrades.map(upgrade=>{
    const can_unlock=!upgrade.evaluateLocks||!!upgrade.evaluateLocks(g);
    if(upgrade.calculateEffects)upgrade.calculateEffects(upgrade,g);
    return {upgrade:upgrade.name,can_unlock,effects:{...upgrade.effects}};
  });
  cases.push({name:setup.name,initial,expected,sources:native(g).queue.sources});
}
const file=path.join(root,'crates/kitten-core/tests/fixtures/upgrades-alpha-r3.json');
const data=JSON.stringify({cases},null,2)+'\n';
if(process.argv.includes('--check'))assert.equal(fs.readFileSync(file,'utf8'),data);else fs.writeFileSync(file,data);
console.log(`${contexts.length*catalog.upgrades.length} Workshop upgrade queries ${process.argv.includes('--check')?'verified':'generated'}.`);
