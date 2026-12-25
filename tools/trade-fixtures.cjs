const {reference,root}=require('./reference.cjs');
const {catalog,native,seed}=require('./reference-state.cjs');
const {action}=require('./reference-actions.cjs');
const fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict');
const trade=(race,amount)=>({trade:{race,amount}}),embassy=(nation,amount)=>({build_embassy:{nation,amount}});
const resources={catnip:5000,wood:1e8,minerals:1e8,iron:1e8,slab:1e8,ivory:1e8,scaffold:1e8,titanium:1e8,unobtainium:1e8,manpower:1e8,gold:1e8,culture:1e8,spice:1e4,ship:100};
const cases=[];
for(const race of catalog.races.map(row=>row.name))for(const season of [0,3])cases.push({name:`trade_${race}_season_${season}`,setup:{races:[race],resources,calendar:{season}},prepare:g=>{for(const res of g.resPool.resources)res.unlocked=true;g.diplomacy.get(race).embassyLevel=race==='leviathans'?0:25;g.diplomacy.get('leviathans').duration=2000;g.diplomacy.get('leviathans').energy=2;},steps:[{action:trade(race,{count:1})},{action:trade(race,{count:25})},{action:trade(race,'half')},{action:trade(race,'fifth')},{action:trade(race,'all')}]});
cases.push(
 {name:'unavailable_partner_and_insufficient_trade_stock',setup:{resources:{gold:15,manpower:50,minerals:999},races:['lizards']},steps:[{action:trade('sharks',{count:1}),succeeds:false},{action:trade('lizards',{count:1}),succeeds:false},{action:trade('lizards',{count:0}),succeeds:false}]},
 {name:'trade_offers_require_unlocked_resources',setup:{resources,races:['sharks'],embassies:{sharks:25}},steps:[{action:trade('sharks',{count:25})},{ticks:1},{action:trade('sharks',{count:25})}]},
 {name:'diplomatic_policies_and_merchant_counter',setup:{resources,races:['lizards','nagas','zebras'],buildings:{tradepost:12},upgrades:['caravanserai'],policies:['sharkRelationsMerchants','lizardRelationsDiplomats','zebraRelationsAppeasement','nagaRelationsArchitects'],embassies:{nagas:50,lizards:250}},prepare:g=>{g.stats.getStatCurrent('totalTrades').val=9999;for(const res of g.resPool.resources)res.unlocked=true;},steps:[{action:trade('lizards',{count:2})},{action:trade('nagas',{count:100})},{action:trade('zebras',{count:100})}]},
 {name:'iron_will_trade_volume_and_embassy_scaling',setup:{resources,races:['lizards'],buildings:{warehouse:0},embassies:{lizards:50}},prepare:g=>{g.ironWill=true;for(const res of g.resPool.resources)res.unlocked=true;},steps:[{action:trade('lizards',{count:100})}]},
 {name:'exploration_hidden_priority_and_no_new_race_refund',setup:{resources,races:['lizards','sharks','griffins'],techs:['nuclearFission']},steps:[{action:'explore'},{action:'explore'},{action:'explore'},{action:'explore'},{action:'explore'}]},
 {name:'first_emissary_at_year_twenty',setup:{calendar:{year:19,season:3,day:99.9}},steps:[{ticks:1},{ticks:1}]},
 {name:'karma_and_diplomacy_emissary_gates',setup:{calendar:{year:5},karma_kittens:1},steps:[{ticks:1}]},
 {name:'navigation_emissary_priority',setup:{resources:{ship:1},perks:['navigationDiplomacy']},steps:[{ticks:1}]},
 {name:'black_sky_iron_will_free_trade_and_leaving',setup:{races:['sharks'],challenges:['blackSky'],resources:{iron:1e6,wood:1e6,catnip:5000}},steps:[{ticks:1},{action:trade('sharks',{count:1})},{action:trade('griffins',{count:1})},{action:{build:'hut'}},{ticks:1},{action:trade('sharks',{count:1}),succeeds:false}]},
 {name:'embassy_batches_and_policy_thresholds',setup:{buildings:{library:1},resources,races:['nagas','spiders'],techs:['writing'],perks:['diplomacy','ambassadors']},steps:[{action:embassy('nagas',{count:20})},{action:embassy('spiders',{count:10})},{ticks:1},{action:{purchase:{policy:'nagaRelationsArchitects'}}},{action:embassy('nagas',{count:25})},{ticks:1}]},
 {name:'embassy_requires_writing_and_discovery',setup:{resources,races:['nagas']},steps:[{action:embassy('nagas',{count:1}),succeeds:false},{action:embassy('spiders',{count:1}),succeeds:false}]},
 {name:'shark_scribes_wait_for_new_day',setup:{resources,races:['sharks'],policies:['sharkRelationsScribes'],embassies:{sharks:25},calendar:{year:800,day:0.9}},steps:[{action:trade('sharks',{count:1})},{ticks:1},{action:trade('sharks',{count:25})}]},
 {name:'shark_scribes_chronospheres_and_black_libraries',setup:{resources,races:['sharks'],policies:['sharkRelationsScribes'],embassies:{sharks:50},transcendence:{blackLibrary:10},calendar:{year:4000,day:0.9}},prepare:g=>{g.startedWithoutChronospheres=false;g.time.flux=2000;},steps:[{ticks:1},{action:trade('sharks',{count:25})}]},
 {name:'elders_feed_cap_trade_duration_and_departure',setup:{races:['lizards','leviathans'],resources:{...resources,necrocorn:30},policies:['feedingFrenzy']},prepare:g=>{g.diplomacy.get('leviathans').duration=2000;},steps:[{action:{feed_elders:{count:1}}},{action:{feed_elders:'all'}},{action:trade('leviathans',{count:1})},{action:{feed_elders:'all'}},{ticks:10}]},
 {name:'undo_penalty_guarantees_worst_trade_rolls',setup:{resources,races:['griffins','lizards','sharks']},prepare:g=>{g.diplomacy.nonRandomTrades=5;g.diplomacy.nonRandomResetDays=45;for(const res of g.resPool.resources)res.unlocked=true;},steps:[{action:trade('griffins',{count:2})},{action:trade('lizards',{count:2})},{action:trade('sharks',{count:3})},{ticks:10}]},
 {name:'ambassadors_rank_skill_and_supply',setup:{resources:{...resources,spice:2,culture:20},races:['lizards','sharks','griffins','nagas','zebras','spiders','dragons'],buildings:{field:100,hut:8},perks:['ambassadors'],kittens:8},prepare:g=>{g.village.getJob('ambassador').unlocked=true;for(const cat of g.village.sim.kittens){cat.skills.ambassador=150;cat.rank=3;}},steps:[{action:{assign:'ambassador'}},{action:{assign:'ambassador'}},{ticks:1},{ticks:9},{action:trade('lizards',{count:1})},{action:{unassign:'ambassador'}},{ticks:1}]},
);
cases.push(
 {name:'embassy_queue_and_cheapest_ties',setup:{resources,races:['lizards','sharks'],techs:['writing'],perks:['ambassadors','treaties']},steps:[{ticks:1},{action:{enqueue:{target:{embassy:'lizards'},amount:{count:1}}}},{action:{enqueue:{target:'cheapest_embassy',amount:'fill'}}},{ticks:10},{ticks:10},{ticks:10}]},
 {name:'ambassador_many_workers_and_treaty_slots',setup:{resources:{...resources,culture:500,spice:10},races:['lizards','sharks','griffins','nagas','zebras','spiders','dragons'],embassies:{lizards:1000},perks:['ambassadors','treaties'],buildings:{field:100,hut:8},kittens:12},prepare:g=>{const job=g.village.getJob('ambassador');job.unlocked=true;g.village.assignJob(job,9);job.calculateEffects(job,g);for(const cat of g.village.sim.kittens){cat.skills.ambassador=10000;cat.rank=10;}},steps:[{ticks:1},{action:{unassign:'ambassador'}},{ticks:9},{action:{assign:'ambassador'}},{ticks:1}]},
 {name:'partner_pins_and_elders_auto_pin',setup:{races:['lizards','leviathans']},steps:[{action:{pin_trade_partner:'lizards'}},{action:{pin_trade_partner:'lizards'}},{action:'auto_pin_elders'},{action:{pin_trade_partner:'leviathans'}},{ticks:10}]},
);
cases.push({name:'elders_feed_unlocks_unicorn_tears_and_discards_fractions',setup:{races:['lizards','leviathans'],resources:{necrocorn:25.5}},prepare:g=>{g.religion.getZU('marker').val=4;g.religion.getZU('marker').on=4;g.diplomacy.get('leviathans').duration=2000;},steps:[{action:{feed_elders:'all'}},{action:{feed_elders:{count:0}}},{ticks:10}]});
function snapshot(g){
 const state=native(g);
 return {statistics:state.statistics,achievements:state.achievements,unicorn_tears_unlocked:!!g.challenges.getChallenge('unicornTears').unlocked,diplomacy:state.diplomacy,resources:state.resources.map(row=>row.amount),conversions:state.resources.map(row=>row.conversion_rate),rates:state.resources.map(row=>row.rate),policies:state.items.policies,queue:state.queue,queue_eta:g.time.queue.getFirstItemEtaDay()[1]?g.time.queue.getFirstItemEtaDay()[0]:null,queue_sources:state.queue.sources,ambassador_limit:g.village.getJobLimit('ambassador'),jobs:state.village.kittens.map(row=>row.job),
 queries:catalog.races.map(row=>{const race=g.diplomacy.get(row.name);return {race:row.name,standing:g.diplomacy.getFinalStanding(race),volume:g.diplomacy.getTradeVolume(),prices:[g.diplomacy.getManpowerCost(),g.diplomacy.getGoldCost(),race.buys[0].val*g.diplomacy.getTradeVolume()],maximum:g.diplomacy.getMaxTradeAmt(race)||0,chances:race.sells.map(offer=>g.diplomacy.getResourceTradeChance(offer,race))};})};
}
const scenarios=[];
for(const test of cases)for(const draws of [[0.5],[0.01],[0.99],[0,0.03,0.45,0.99,0.25,0.7]]) {
 const {game:g,sandbox:s}=reference();seed(g,test.setup);test.prepare?.(g);g.village.updateResourceProduction();g.updateCaches();
 let consumed=0;s.Math.random=()=>draws[consumed++%draws.length];g.rand=ratio=>Math.floor(s.Math.random()*ratio);
 const scenario={name:`${test.name}_${draws.join('_')}`,initial:native(g),draws,steps:[]};
 for(const step of test.steps){
  if(step.ticks!==undefined)for(let i=0;i<step.ticks;i++)g.tick();
  else assert.equal(action(g,s,step.action),step.succeeds??true,`${scenario.name} ${JSON.stringify(step.action)}`);
  scenario.steps.push({...step,expected:snapshot(g),draws_consumed:consumed});
 }
 scenarios.push(scenario);
}
const file=path.join(root,'crates/kitten-core/tests/fixtures/trade-alpha-r3.json'),data=JSON.stringify({scenarios},null,2)+'\n';
if(process.argv.includes('--check'))assert.equal(fs.readFileSync(file,'utf8'),data);else fs.writeFileSync(file,data);
console.log(`${scenarios.length} trade, embassy and ambassador scenarios ${process.argv.includes('--check')?'verified':'generated'}.`);
