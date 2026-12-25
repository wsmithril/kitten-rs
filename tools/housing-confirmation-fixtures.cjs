const {reference,root}=require('./reference.cjs');
const {native,seed}=require('./reference-state.cjs');
const fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict');
const cases=[];
for(const accepted of [false,true]){
  const {game:g,sandbox:s}=reference();
  seed(g,{techs:['archery'],resources:{catnip:1000,wood:1000}});
  g.bld.get('hut').unlocked=true;
  const requests=[];
  s.dojo.Deferred=class { callback(result){this.result=result;} };
  g.ui.confirm=(_title,_text,yes,no)=>requests.push({yes,no});
  g.time.queue.addToQueue('hut','buildings');
  const initial=native(g);
  const snapshot=()=>({huts:g.bld.get('hut').val,wood:g.resPool.get('wood').value,iron_will:g.ironWill,entries:native(g).queue.entries,pending:requests.length});
  g.tick();assert.equal(requests.length,1);
  const waiting=snapshot(),request=requests.shift();
  if(accepted)request.yes();else request.no();
  const confirmed=snapshot();
  for(let i=0;i<10;i++)g.tick();
  cases.push({accepted,initial,waiting,confirmed,after_ten_ticks:snapshot()});
}
const file=path.join(root,'crates/kitten-core/tests/fixtures/housing-confirmation-alpha-r3.json');
const data=JSON.stringify({cases},null,2)+'\n';
if(process.argv.includes('--check'))assert.equal(fs.readFileSync(file,'utf8'),data);else fs.writeFileSync(file,data);
console.log('Iron Will queue confirmation acceptance and denial '+(process.argv.includes('--check')?'verified.':'generated.'));
