const {reference,root}=require('./reference.cjs');
const {native,seed}=require('./reference-state.cjs');
const fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict');

function finish(g){
 g.calculateAllEffects();g.village.updateHappines();g.village.updateResourceProduction();g.updateCaches();
 for(const row of g.resPool.resources)g.resPool.updateMaxValue(row);
}
function snapshot(g,s){
 const state=native(g),controller=new s.com.nuclearunicorn.game.ui.CrashBcoinButtonController(g);
 return {resources:state.resources,settings:state.settings,cosmic_radiation:state.cosmic_radiation,market:state.market,
  calendar:state.calendar,smelter_active:g.bld.get('smelter').on,price:g.calendar.getCryptoPrice(),crash_price:controller.getPrices()[0].val};
}
function perform(g,s,operation){
 const [kind,arg]=typeof operation==='string'?[operation]:Object.entries(operation)[0];
 switch(kind){
 case 'buy_blackcoin':case 'sell_blackcoin':
  if(!g.science.get('blackchain').researched&&g.resPool.get('blackcoin').value<=0)return false;
  g.diplomacy[kind==='buy_blackcoin'?'buyBcoin':'sellBcoin']();return true;
 case 'set_blackcoin_mode': {
  const old=g.opts.hodl,next=arg==='quoted';if(old!==next){g.opts.hodl=next;g.diplomacy.sellBcoin(old);}return true;
 }
 case 'crash_blackcoin':{
  if(!g.science.get('antimatter').researched||!g.workshop.get('invisibleBlackHand').researched)return false;
  const c=new s.com.nuclearunicorn.game.ui.CrashBcoinButtonController(g),price=c.getPrices()[0].val;
  if(g.calendar.getCryptoPrice()<=550||g.resPool.get('timeCrystal').value<price)return false;
  g.resPool.addResEvent('timeCrystal',-price);g.calendar.correctCryptoPrice();return true;
 }
 default:throw Error(kind);
 }
}
const definitions=[];
for(const hodl of [false,true])for(const balance of [0,1,10000,1e12])definitions.push({name:`buy_sell_${hodl}_${balance}`,
 setup:{techs:['blackchain'],resources:{relic:balance,blackcoin:2}},prepare:g=>{g.opts.hodl=hodl;},
 steps:[{action:'buy_blackcoin'},{action:'sell_blackcoin'},{action:{set_blackcoin_mode:hodl?'simulated':'quoted'}},{action:'buy_blackcoin'},{action:{set_blackcoin_mode:hodl?'quoted':'simulated'}}]});
definitions.push({name:'market_locked',steps:[{action:'buy_blackcoin',succeeds:false},{action:'sell_blackcoin',succeeds:false},{action:'crash_blackcoin',succeeds:false}]});
definitions.push({name:'owned_coin_without_blackchain',setup:{resources:{relic:100000,blackcoin:3}},steps:[{action:'sell_blackcoin'},{action:'buy_blackcoin',succeeds:false}]});
for(const hodl of [false,true])for(const price of [550,550.000001,1000,1100,64000])definitions.push({name:`crash_${hodl}_${price}`,
 setup:{techs:['antimatter'],upgrades:['invisibleBlackHand'],resources:{timeCrystal:1e12,relic:1e12,blackcoin:10}},
 prepare:g=>{g.opts.hodl=hodl;g.server.bcoinPrice=price;g.calendar.cryptoPrice=price;},
 steps:[{action:'crash_blackcoin',succeeds:price>550},{ticks:11}]});
for(const completed of [0,1])for(const count of [0,1,100,10000])definitions.push({name:`late_crash_${completed}_${count}`,
 setup:{techs:['antimatter'],upgrades:['invisibleBlackHand'],resources:{timeCrystal:1e12,burnedParagon:10000},challenge_completions:{'1000Years':completed},buildings:{factory:100}},
 prepare:g=>{g.opts.hodl=false;for(const id of ['moonOutpost','spaceElevator','orbitalArray'])Object.assign(g.space.getBuilding(id),{val:count,on:count});g.diplomacy.get('leviathans').energy=100;finish(g);},
 steps:[{action:'crash_blackcoin'},{action:'crash_blackcoin'},{ticks:1}]});
for(const eligible of [false,true])for(const suppressed of [false,true])definitions.push({name:`cosmic_${eligible}_${suppressed}`,
 setup:{techs:['calendar','agriculture','mining'],buildings:{field:20,hut:1,library:1,mine:5,smelter:2},resources:{catnip:1000,wood:500,minerals:500},kittens:1,jobs:{farmer:1}},
 prepare:g=>{g.isCMBREnabled=eligible;g.opts.disableCMBR=suppressed;finish(g);},steps:[{ticks:1},{ticks:11}]});
for(const safety of [false,true])for(const iron of [0,95,95.00001,100])definitions.push({name:`iw_smelter_${safety}_${iron}`,
 setup:{buildings:{smelter:2},resources:{wood:500,minerals:500,iron}},
 prepare:g=>{g.ironWill=true;g.opts.IWSmelter=safety;finish(g);g.resPool.get('iron').maxValue=100;},steps:[{ticks:1},{ticks:1}]});

const scenarios=[];
for(const test of definitions){
 const {game:g,sandbox:s}=reference();seed(g,test.setup);test.prepare?.(g);s.Math.random=()=>.5;
 const scenario={name:test.name,initial:native(g),steps:[]};
 for(const step of test.steps){
  if(step.ticks!==undefined)for(let i=0;i<step.ticks;i++)g.tick();
  else assert.equal(perform(g,s,step.action),step.succeeds??true,`${test.name}: ${JSON.stringify(step.action)}`);
  scenario.steps.push({...step,expected:snapshot(g,s)});
 }
 scenarios.push(scenario);
}
const file=path.join(root,'crates/kitten-core/tests/fixtures/market-alpha-r3.json');
const data=JSON.stringify({scenarios},null,2)+'\n';
if(process.argv.includes('--check'))assert.equal(fs.readFileSync(file,'utf8'),data);else fs.writeFileSync(file,data);
console.log(`${scenarios.length} Blackcoin, Cosmic Radiation and Iron Will Smelter scenarios ${process.argv.includes('--check')?'verified':'generated'}.`);
