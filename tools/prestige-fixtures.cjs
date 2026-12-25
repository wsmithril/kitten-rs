const {reference,root}=require('./reference.cjs');
const {catalog,native,seed}=require('./reference-state.cjs');
const {action}=require('./reference-actions.cjs');
const fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict');
function reward(g){const reward=g.getResetPrestige();return {karma_kittens:reward.karmaKittens,paragon:reward.paragonPoints};}
function bonus(g){const rewards=g.getResetPrestige();return g.prestige.getResetBonusBreakdown(rewards.paragonPoints,g.getUnlimitedDR(rewards.karmaKittens,5)-g.resPool.get('karma').value);}
function query(g){return {production:g.prestige.getParagonProductionRatio(),storage:g.prestige.getParagonStorageRatio(),rewards:reward(g),bonus:bonus(g)};}
const sephirot=['malkuth','yesod','hod','netzach','tiferet','gevurah','chesed','binah','chokhmah','keter'];
const ratios=[];
for(const perks of [[],['malkuth'],sephirot]) {
 const {game:g}=reference();seed(g,{perks});
 const context={name:perks.join('_')||'no_sephirot',initial:native(g),cases:[]};
 for(const paragon of [0,1,100,199.999,200,1000,1e6])for(const burned of [0,100,1000,1e6])for(const year of [0,39999,40000,40001]){
  g.resPool.get('paragon').value=paragon;g.resPool.get('burnedParagon').value=burned;g.calendar.year=year;
  context.cases.push({paragon,burned,year,expected:query(g)});
 }
 ratios.push(context);
}
const rewards=[];
for(const anarchy of [false,true])for(const holyGenocide of [0,3])for(const kittens of [0,35,36,60,70,71,100,150,300,750,1000])for(const karma of [0,100]){
 const {game:g}=reference();seed(g,{resources:{paragon:199,burnedParagon:100},transcendence:{holyGenocide},karma_kittens:karma});
 const challenge=g.challenges.getChallenge('anarchy');challenge.researched=anarchy;challenge.on=anarchy?1:0;g.resPool.get('kittens').value=kittens;
 rewards.push({anarchy,holy_genocide:holyGenocide,scaling:g.getEffect('simScalingRatio'),kittens,karma_kittens:karma,previous_karma:g.resPool.get('karma').value,expected:reward(g),bonus:bonus(g)});
}
const purchase=id=>({purchase:{perk:id}});
const base={techs:['metaphysics','calendar','agriculture'],resources:{paragon:1e6,burnedParagon:1000,catnip:5000,wood:1e6,minerals:1e6,iron:1e6,coal:1e6,oil:1e6,gold:5000,culture:1e6,faith:500},buildings:{field:20,library:2,workshop:3,smelter:2,calciner:1,magneto:1,reactor:1,steamworks:1,hut:2},kittens:2,jobs:{scholar:1,farmer:1}};
const cases=[
 {name:'metaphysics_required',setup:{resources:{paragon:100}},steps:[{action:purchase('engeneering'),succeeds:false},{ticks:11}]},
 {name:'locked_perks_and_price_chain',setup:base,steps:[{action:purchase('goldenRatio'),succeeds:false},{action:purchase('engeneering')},{action:purchase('goldenRatio')},{action:purchase('divineProportion')},{action:purchase('vitruvianFeline')},{action:purchase('renaissance')},{action:purchase('engeneering'),succeeds:false},{ticks:11}]},
 {name:'diplomacy_ambassadors_and_treaties',setup:{...base,races:['lizards'],embassies:{lizards:25},techs:['metaphysics','calendar','agriculture','writing']},steps:[{action:purchase('diplomacy')},{action:purchase('ambassadors')},{action:purchase('treaties')},{ticks:11}]},
 {name:'insufficient_paragon',setup:{techs:['metaphysics'],resources:{paragon:4.999}},steps:[{action:purchase('engeneering'),succeeds:false},{ticks:1}]},
 {name:'dark_future_boundary',setup:{...base,calendar:{year:39999,season:3,day:99.9}},steps:[{ticks:1},{ticks:11}]},
 {name:'millennium_pact_karma',setup:{...base,calendar:{year:999,season:3,day:99.9},buildings:{field:500,hut:50,chapel:1,library:2},kittens:100,transcendence:{mausoleum:5,holyGenocide:3},religion:{transcendenceTier:26}},steps:[{ticks:1},{ticks:11}]},
];
for(const perk of catalog.perks)cases.push({name:`purchase_${perk.name}`,setup:base,prepare:g=>{g.prestige.getPerk(perk.name).unlocked=true;},steps:[{action:purchase(perk.name)},{ticks:1},{ticks:11}]});
for(const points of [99,100,100.5,101])for(const ironWill of [false,true])for(const star of [false,true])cases.push({name:`burn_${points}_iw_${ironWill}_star_${star}`,setup:{buildings:{library:1},techs:['metaphysics'],resources:{paragon:points,burnedParagon:5},perks:['engeneering']},prepare:g=>{g.ironWill=ironWill;g.achievements.get('spaceOddity').starUnlocked=star;},steps:[{action:'burn_paragon'},{ticks:11}]});
cases.push({name:'burn_zero',steps:[{action:'burn_paragon',succeeds:false}]},
 {name:'burn_black_sky_keeps_cached_trade_terms',setup:{resources:{paragon:101},challenges:['blackSky']},steps:[{ticks:1},{action:'burn_paragon'},{ticks:11}]});
function snapshot(g,s){const state=native(g);return {statistics:state.statistics,achievements:state.achievements,queries:query(g),resources:state.resources,rates:state.resources.map(row=>row.rate),perks:state.items.perks,policies:state.items.policies,buildings:state.buildings,workshop_capacities:state.workshop_capacities,queue:state.queue,religion:state.religion,karma_kittens:state.karma_kittens,building_prices:catalog.buildings.map(row=>{const Controller=row.stages?s.classes.ui.btn.StagingBldBtnController:s.classes.ui.btn.BuildingBtnModernController;const controller=new Controller(g),model=controller.fetchModel({building:row.name});return controller.getPrices(model).map(price=>price.val);})};}
const scenarios=[];
for(const test of cases){
 const {game:g,sandbox:s}=reference();seed(g,test.setup);test.prepare?.(g);g.village.updateResourceProduction();g.updateCaches();
 const scenario={name:test.name,initial:native(g),steps:[]};
 for(const step of test.steps){if(step.ticks!==undefined)for(let i=0;i<step.ticks;i++)g.tick();else assert.equal(action(g,s,step.action),step.succeeds??true,`${test.name} ${JSON.stringify(step.action)}`);scenario.steps.push({...step,expected:snapshot(g,s)});}
 scenarios.push(scenario);
}
const file=path.join(root,'crates/kitten-core/tests/fixtures/prestige-alpha-r3.json'),data=JSON.stringify({ratios,rewards,scenarios},null,2)+'\n';
if(process.argv.includes('--check'))assert.equal(fs.readFileSync(file,'utf8'),data);else fs.writeFileSync(file,data);
console.log(`${ratios.reduce((sum,context)=>sum+context.cases.length,0)} Paragon ratios, ${rewards.length} reset rewards, ${scenarios.length} Metaphysics scenarios ${process.argv.includes('--check')?'verified':'generated'}.`);
