const {reference,root}=require('./reference.cjs');
const {native,catalog}=require('./reference-state.cjs');
const fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict');
const scenarios=[];
for(const setup of [
  {name:'basic',count:3},
  {name:'industrial',count:30,upgraded:true},
  {name:'solar_summer',count:30,upgraded:true,stage:1,season:1},
  {name:'solar_winter',count:30,upgraded:true,stage:1,season:3},
  {name:'atheism',count:3,upgraded:true,challenge:'atheism'},
  {name:'unicorn_tears',count:3,challenge:'unicornTears'},
  {name:'anarchy',count:3,challenge:'anarchy'},
  {name:'culture_policy',count:3,upgraded:true,policies:['nagaRelationsCultists']},
  {name:'masonry_policy',count:3,upgraded:true,policies:['nagaRelationsMasons']},
]){
  const {game:g}=reference();
  for(const row of g.bld.buildingsData){row.val=row.on=setup.count;if(row.stages)row.stage=setup.stage||0;}
  for(const id of setup.policies||[])g.science.getPolicy(id).researched=true;
  if(setup.challenge)g.challenges.getChallenge(setup.challenge).active=true;
  if(setup.upgraded){
    for(const row of [...g.workshop.upgrades,...g.workshop.zebraUpgrades,...g.science.techs])row.researched=true;
    for(const row of g.religion.religionUpgrades)row.val=row.on=2;
  }
  for(const [id,value]of Object.entries({ship:50,karma:100,sorrow:5,gflops:1000}))g.resPool.get(id).value=value;
  g.calendar.season=setup.season||0;
  g.calculateAllEffects();g.updateCaches();
  const initial=native(g);
  for(const [index,row]of catalog.buildings.entries()) {
    const source=g.bld.get(row.name);
    initial.buildings[index].automation=typeof source.isAutomationEnabled==='boolean'?source.isAutomationEnabled:null;
    initial.buildings[index].effects={...g.bld.getBuildingExt(row.name).get('effects')};
  }
  const expected=[];
  for(const row of catalog.buildings){
    const b=g.bld.get(row.name);
    if(b.calculateEffects)b.calculateEffects(b,g);
    else if(b.updateEffects)b.updateEffects(b,g);
    expected.push({building:row.name,recalculates_on_change:typeof b.calculateEffects==='function',effects:{...g.bld.getBuildingExt(row.name).get('effects')}});
  }
  scenarios.push({name:setup.name,initial,expected});
}
const data=JSON.stringify({baseline:catalog.baseline,scenarios},null,2)+'\n';
const filename=path.join(root,'crates/kitten-core/tests/fixtures/buildings-alpha-r3.json');
if(process.argv.includes('--check'))assert.equal(fs.readFileSync(filename,'utf8'),data);else fs.writeFileSync(filename,data);
console.log(`${scenarios.length} building contexts / ${scenarios.reduce((sum,row)=>sum+row.expected.length,0)} effect comparisons.`);
