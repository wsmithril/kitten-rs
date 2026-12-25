const {reference,root}=require('./reference.cjs');
const {appearance}=require('./reference-state.cjs');
const fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict');
const {game:g,sandbox}=reference();
const Kitten=sandbox.com.nuclearunicorn.game.village.Kitten;
const seeds=[0,1,2,42,999998,999999,1000000,4294967295,...Array.from({length:101},(_,i)=>i*9999)];
const identities=seeds.map(seed=>{const kitten=new Kitten(seed);return {...appearance(kitten),seed,name:kitten.name,surname:kitten.surname,aptitude:kitten.trait.name};});
const missing={age:new Set([5,43]),fur_color:new Set(['dark_brown','golden','black','auburn','white','cream']),fur_pattern:new Set(['tabby','torbie','calico','spotted']),rarity:new Set(['uncommon','rare','exceptional'])};
for(const row of identities)for(const [field,values]of Object.entries(missing))values.delete(row[field]);
for(let seed=0;seed<1000000&&Object.values(missing).some(values=>values.size);seed++){
 const k=new Kitten(seed),row=appearance(k);let added=false;
 for(const [field,values]of Object.entries(missing))if(values.delete(row[field]))added=true;
 if(added)identities.push({...row,seed,name:k.name,surname:k.surname,aptitude:k.trait.name});
}
assert.ok(Object.values(missing).every(values=>values.size===0));
const bonuses=[];
g.village.sim.addKitten();
const leader=g.village.sim.kittens[0];g.village.makeLeader(leader);
const crafts=['beam','slab','steel','plate','alloy','concrate','kerosene','thorium'];
for(const aptitude of leader.traits)for(const monarchy of [false,true])for(const burned of [0,1000,1e8]) {
  leader.trait=aptitude;g.science.getPolicy('monarchy').researched=monarchy;g.resPool.get('burnedParagon').value=burned;
  const prices=()=>[{name:'science',val:100},{name:'faith',val:100},{name:'gold',val:100},{name:'wood',val:100}];
  bonuses.push({aptitude:aptitude.name,monarchy,burned,
    numeric_bonus:['scientist','wise'].includes(aptitude.name)?0:g.village.getEffectLeader(aptitude.name,0),
    science_prices:g.village.getEffectLeader('scientist',prices()),wise_prices:g.village.getEffectLeader('wise',prices()),
    crafts:crafts.map(craft=>({craft,ratio:g.getResCraftRatio(craft)})),
  });
}
const filename=path.join(root,'crates/kitten-core/tests/fixtures/census-alpha-r3.json');
const data=JSON.stringify({identities,bonuses},null,2)+'\n';
if(process.argv.includes('--check'))assert.equal(fs.readFileSync(filename,'utf8'),data);else fs.writeFileSync(filename,data);
console.log(`${identities.length} kitten identities / ${bonuses.length} leader trait contexts ${process.argv.includes('--check')?'verified':'generated'}.`);
