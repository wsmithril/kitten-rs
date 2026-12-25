const {reference,root}=require('./reference.cjs');
const {native,seed}=require('./reference-state.cjs');
const fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict');
const outside={month:1,day:1},holiday={month:12,day:15};
function setDate(s,date){const Base=s.Date;s.Date=class extends Base{getMonth(){return date.month-1;}getDate(){return date.day;}};}
function available(g){return !g.isEldermass()&&g.resPool.get('elderBox').value>0
 &&(g.villageTab.visible||g.bld.get('hut').on>0||g.resPool.get('kittens').unlocked||g.resPool.get('zebras').unlocked||g.time.getVSU('usedCryochambers').val>0)
 &&(g.village.getKittens()>=5||g.resPool.get('zebras').value>0);}
function snapshot(g){const state=native(g);return {resources:state.resources,karma_kittens:state.karma_kittens,religion:state.religion,items:state.items,effects:state.effects,unlocked_tabs:state.unlocked_tabs};}
const definitions=[];
for(const date of [{month:12,day:14},holiday,{month:12,day:31},outside])for(const balance of [0,.25,1,2])definitions.push({name:`check_${date.month}_${date.day}_${balance}`,resources:{elderBox:balance},steps:[{check:date},{check:date},{redeem:date},{ticks:1}]});
for(const cats of [0,4,5])definitions.push({name:`management_cats_${cats}`,kittens:cats,steps:[{redeem:outside}]});
definitions.push({name:'management_zebra',kittens:0,resources:{zebras:1},steps:[{redeem:outside}]});
for(const karma of [0,6375,25000,50000])definitions.push({name:`karma_${karma}`,karma_kittens:karma,steps:[{redeem:outside},{ticks:1}]});
for(const paragon of [99,100,500,500.01,1000,2000])definitions.push({name:`paragon_${paragon}`,resources:{paragon},steps:[{redeem:outside},{ticks:1}]});
for(const timeCrystal of [0,1,100,100.01,2000,3000])definitions.push({name:`tc_${timeCrystal}`,resources:{timeCrystal,paragon:100},perks:['anachronomancy'],upgrades:['stasisChambers'],steps:[{redeem:outside},{ticks:1}]});
for(const sorrow of [0,2.4999,2.5,10])for(const pyramids of [2,3])definitions.push({name:`sorrow_${sorrow}_${pyramids}`,resources:{sorrow,timeCrystal:1},perks:['megalomania','anachronomancy'],upgrades:['stasisChambers'],ziggurat:{blackPyramid:pyramids},steps:[{redeem:outside},{ticks:1}]});
for(const epiphany of [0,10,10.001,1000,2000])definitions.push({name:`epiphany_${epiphany}`,religion_upgrades:{apocripha:1},religion:{faithRatio:epiphany},perks:['megalomania'],steps:[{redeem:outside},{ticks:1}]});
for(const tier of [0,10,11])definitions.push({name:`tier_${tier}`,religion_upgrades:{apocripha:1,transcendence:1},religion:{transcendenceTier:tier,faithRatio:100},steps:[{redeem:outside},{ticks:1}]});
definitions.push({name:'four_metaphysics',perks:['engeneering'],resources:{elderBox:4},religion_upgrades:{apocripha:1,transcendence:1},steps:Array.from({length:4},()=>({redeem:outside})).concat({ticks:1})});
for(const compedium of [0,500000,500001])for(const necrocorn of [0,1000])definitions.push({name:`compendiums_${compedium}_${necrocorn}`,buildings:{chronosphere:1},resources:{compedium,necrocorn},perks:['engeneering'],ziggurat:{unicornGraveyard:2,unicornNecropolis:1},steps:[{redeem:outside},{ticks:1}]});
for(const burnedParagon of [0,500,500.01,1500,2000])definitions.push({name:`burned_${burnedParagon}`,buildings:{chronosphere:1},resources:{burnedParagon},prepare:g=>{g.diplomacy.get('leviathans').energy=g.diplomacy.getMarkerCap();},steps:[{redeem:outside},{ticks:1}]});
definitions.push({name:'fractional_box_unwrap',resources:{elderBox:.25},steps:[{redeem:outside},{redeem:outside}]});
const scenarios=[];
for(const test of definitions){
 const {game:g,sandbox:s}=reference();
 seed(g,{...test,buildings:{hut:3,...test.buildings},kittens:test.kittens??5,resources:{elderBox:1,catnip:100,...test.resources}});
 test.prepare?.(g);s.Math.random=()=>.5;
 const scenario={name:test.name,initial:native(g),steps:[]};
 for(const step of test.steps){
  let result=null;
  if(step.check){setDate(s,step.check);const before=g.resPool.get('elderBox').value;g.checkEldermass();if(g.resPool.get('elderBox').value!==before)result=g.isEldermass()?'received':'repaired';}
  if(step.redeem){setDate(s,step.redeem);result=available(g);if(result)g.redeemGift();}
  if(step.ticks)for(let i=0;i<step.ticks;i++)g.tick();
  scenario.steps.push({...step,result,expected:snapshot(g)});
 }
 scenarios.push(scenario);
}
const file=path.join(root,'crates/kitten-core/tests/fixtures/eldermass-alpha-r3.json');
const data=JSON.stringify({scenarios},null,2)+'\n';
if(process.argv.includes('--check'))assert.equal(fs.readFileSync(file,'utf8'),data);else fs.writeFileSync(file,data);
console.log(`${scenarios.length} Eldermass scenarios ${process.argv.includes('--check')?'verified':'generated'}.`);
