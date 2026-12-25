const { reference, root } = require("./reference.cjs");
const { action } = require("./reference-actions.cjs");
const fs = require("node:fs"), path = require("node:path"), assert = require("node:assert/strict");
const {catalog,native,metrics,seed}=require("./reference-state.cjs");
const upgrade=id=>({purchase:{upgrade:id}});
const definitions=[
  {name:"mining_smelting_workshop_and_crafting",setup:{buildings:{field:30,hut:2,library:4,barn:2},techs:["calendar","agriculture"],resources:{catnip:1000,wood:1000,minerals:2000,science:2500},kittens:2},steps:[
    {action:{research:"mining"}},{ticks:1},{action:{build:"mine"}},{action:{assign:"miner"}},{action:{build:"workshop"}},{ticks:10},
    {action:{research:"metal"}},{ticks:1},{action:{build:"smelter"}},{ticks:20},
    {action:upgrade("mineralAxes")},{ticks:6},{action:{craft:["beam",1]}},{ticks:10},
  ]},
  {name:"smelter_fractional_inputs_and_switches",setup:{buildings:{smelter:1},resources:{wood:0.025,minerals:0.1}},steps:[
    {ticks:1},{ticks:4},{ticks:1},{action:{toggle:"smelter"}},{ticks:2},{action:{toggle:"smelter"}},{ticks:1},{ticks:6},
  ]},
  {name:"pastures_hoes_and_storage_upgrades",setup:{buildings:{field:20,hut:2,library:4,barn:2,workshop:1},techs:["calendar","agriculture","animal"],resources:{catnip:2000,wood:2000,minerals:2000,iron:100,science:2500},kittens:2,jobs:{farmer:1,woodcutter:1}},steps:[
    {ticks:1},{action:{build:"pasture"}},{action:{build:"pasture"}},{ticks:8},
    {action:upgrade("mineralHoes")},{ticks:6},{action:upgrade("stoneBarns")},{ticks:6},{action:{craft:["slab",1]}},
  ]},
  {name:"sell_prices_and_active_counts",setup:{buildings:{field:2,hut:1,library:1,barn:1},techs:["calendar","agriculture"]},steps:[
    {action:{sell:"field"}},{action:{sell:"library"}},{ticks:1},{action:{sell:"hut"}},{ticks:1},
  ]},
];
const villageBase={buildings:{field:100,hut:10,library:1},resources:{catnip:5000},kittens:8};
const festivalBase={buildings:{field:100,hut:10,library:1},techs:["drama"],kittens:2,
  resources:{catnip:5000,manpower:200000,culture:1000000,parchment:500000}};
definitions.push(
  {name:"housing_from_huts_log_houses_and_mansions",setup:{buildings:{field:50,hut:1,logHouse:2,mansion:1},kittens:5,resources:{catnip:5000}},steps:[
    {ticks:1},{action:{sell:"hut"}},{ticks:1},{action:{sell:"logHouse"}},{ticks:1},{action:{sell:"mansion"}},{ticks:6},
  ]},
  {name:"luxury_happiness_and_working_food_demand",setup:{...villageBase,karma_kittens:30,jobs:{woodcutter:4},resources:{catnip:5000,furs:5,ivory:5,spice:5,unicorns:1,karma:3,elderBox:1,wrappingPaper:1}},steps:[{ticks:1},{ticks:4},{ticks:5},{ticks:10}]},
  {name:"luxury_expiry_preserves_job_cache_phase",setup:{buildings:{field:20,hut:1},kittens:1,jobs:{woodcutter:1},resources:{catnip:1000,furs:0.015}},steps:[{ticks:1},{ticks:1},{ticks:3},{ticks:5},{ticks:1}]},
  {name:"unhappiness_and_food_diminishing_returns",setup:{...villageBase,buildings:{...villageBase.buildings,pasture:200,amphitheatre:100},policies:["liberty"],jobs:{woodcutter:4}},steps:[{ticks:1},{ticks:5},{ticks:5}]},
  {name:"philosophy_luxury_consumption",setup:{...villageBase,policies:["stoicism"],resources:{catnip:5000,furs:1,ivory:1,spice:1}},steps:[{ticks:1},{ticks:9},{ticks:10}]},
  {name:"engineer_factory_limit_and_idle_learning",setup:{buildings:{field:40,hut:1,factory:1},techs:["mechanization"],kittens:2,resources:{catnip:1000},jobs:{engineer:1}},steps:[{action:{assign:"engineer"},succeeds:false},{ticks:11},{action:{sell:"factory"}},{ticks:1},{action:{assign:"engineer"},succeeds:false}]},
  {name:"atheism_priest_limit",setup:{buildings:{field:20,hut:1},techs:["theology"],challenges:["atheism"],kittens:1,resources:{catnip:1000}},steps:[{action:{assign:"priest"},succeeds:false},{ticks:11}]},
  {name:"anarchy_diligent_kittens_and_frozen_skills",setup:{...villageBase,challenges:["anarchy"],jobs:{woodcutter:4}},prepare(g){for(const kitten of g.village.sim.kittens)kitten.skills.woodcutter=150;},steps:[{action:{assign:"woodcutter"},succeeds:false},{ticks:1},{ticks:10}]},
  {name:"neural_networks_skill_sharing",setup:{...villageBase,upgrades:["neuralNetworks"],jobs:{woodcutter:2,scholar:2}},prepare(g){g.village.sim.kittens[7].skills.scholar=50;},steps:[{ticks:1},{ticks:10}]},
  {name:"internet_large_population_skill_frequency",setup:{buildings:{field:1000,hut:60,library:1},upgrades:["internet"],kittens:105,jobs:{woodcutter:1},resources:{catnip:5000}},steps:[{ticks:1},{ticks:1},{ticks:3},{ticks:1},{ticks:5}]},
  {name:"festivals_require_drama_and_resources",setup:{},steps:[{action:{festival:1},succeeds:false}]},
  {name:"festivals_start_refresh_and_accelerate_arrivals",setup:festivalBase,steps:[{action:{festival:0},succeeds:false},{action:{festival:10},succeeds:false},{action:{festival:1}},{ticks:1},{ticks:49},{action:{festival:1}},{ticks:10}]},
  {name:"carnivals_extend_and_batch_festivals",setup:{...festivalBase,perks:["carnivals"]},steps:[{action:{festival:1}},{ticks:10},{action:{festival:10}},{ticks:1},{action:{festival:100}},{ticks:10}]},
  {name:"festivals_need_all_three_resources",setup:{...festivalBase,resources:{manpower:1500,culture:5000,parchment:2499}},steps:[{action:{festival:1},succeeds:false}]},
  {name:"festival_expiry_and_happiness_phase",setup:{...festivalBase,calendar:{festivalDays:1,day:0.9},jobs:{woodcutter:1}},steps:[{ticks:1},{ticks:1},{ticks:4},{ticks:5}]},
  {name:"carnivale_festival_ends_on_luxury_deficit",setup:{...festivalBase,policies:["carnivale"],resources:{...festivalBase.resources,furs:0.01,ivory:1,spice:1},calendar:{festivalDays:10,day:0.9}},steps:[{ticks:1},{ticks:1},{ticks:9}]},
);
definitions.push(
  {name:"clean_energy_pollution_ratio",setup:{buildings:{field:100,hut:10,reactor:2,magneto:1},resources:{catnip:5000,uranium:100,oil:100},kittens:2},steps:[{ticks:1},{ticks:5},{ticks:5}]},
  {name:"housing_ratio_rounding",setup:{buildings:{field:100,hut:9,logHouse:1},transcendence:{holyGenocide:50},resources:{catnip:5000},kittens:10},steps:[{ticks:1},{ticks:10}]},
  {name:"kitten_growth_perks",setup:{buildings:{field:40,hut:2},perks:["willenfluff","pawgan"],resources:{catnip:1000}},steps:[{ticks:1},{ticks:29},{ticks:1},{ticks:31},{ticks:61}]},
  {name:"academy_and_logistics_skill_modifiers",setup:{buildings:{field:40,hut:2,library:1,academy:3},upgrades:["logistics","augumentation"],resources:{catnip:1000},kittens:2,jobs:{woodcutter:1,scholar:1}},prepare(g){g.village.sim.kittens[1].skills.woodcutter=99.99;},steps:[{ticks:1},{ticks:10}]},
  {name:"anarchy_repeated_laziness",setup:{...villageBase,challenges:["anarchy"],challenge_completions:{anarchy:5},jobs:{woodcutter:4}},steps:[{action:{assign:"woodcutter"},succeeds:false},{ticks:1},{ticks:10}]},
  {name:"master_skills_and_challenge_reward_diminishing_returns",setup:{buildings:{field:20,hut:1},kittens:1,jobs:{woodcutter:1},challenge_completions:{anarchy:100},resources:{catnip:1000}},prepare(g){g.village.sim.kittens[0].skills.woodcutter=19999.99;},steps:[{ticks:1},{ticks:10},{ticks:100}]},
  {name:"winter_overcrowding_freezes_a_kitten",setup:{buildings:{field:40,hut:1},kittens:3,resources:{catnip:1000},challenges:["winterIsComing"],calendar:{season:3,weather:"cold"}},steps:[{ticks:1},{ticks:25},{ticks:1}]},
);
for(const pollution of [0,4999999,5000000,1e7,5e7,1e8,5e8,1e9,1e10,1e12]) {
  definitions.push({name:`pollution_village_effects_${pollution}`,setup:{...villageBase,pollution},steps:[{ticks:1},{ticks:5},{ticks:5}]});
}
const censusBase={buildings:{field:100,hut:4,library:2,workshop:1},techs:["civil"],upgrades:["register"],kittens:3,resources:{catnip:5000,science:5000,gold:10000,wood:1000,minerals:1000,iron:1000,coal:1000}};
const setTrait=(g,index,name)=>{const kitten=g.village.sim.kittens[index];kitten.trait=kitten.traits.find(trait=>trait.name===name);};
definitions.push(
  {name:"census_requires_civil_service",setup:{buildings:{field:10,hut:1},kittens:1},steps:[{action:{make_leader:0},succeeds:false},{action:{promote:0},succeeds:false},{action:{favorite:0},succeeds:false},{action:"optimize_jobs",succeeds:false}]},
  {name:"leader_promotion_and_cache_phase",setup:{...censusBase,jobs:{woodcutter:2}},prepare(g){g.village.sim.kittens[2].rank=2;g.village.sim.kittens[2].exp=10000;},steps:[{action:{make_leader:2}},{ticks:1},{action:{promote:2}},{ticks:4},{ticks:5},{ticks:1},{action:{favorite:2}},{action:{unassign_kitten:2}},{action:"remove_leader"},{ticks:10},{action:{make_leader:999},succeeds:false}]},
  {name:"register_assignment_and_removal_ties",setup:{...censusBase,kittens:4},prepare(g){for(let i=0;i<4;i++)g.village.sim.kittens[i].skills.woodcutter=i===3?100:200;},steps:[{action:{make_leader:0}},{action:{assign:"woodcutter"}},{action:{assign:"woodcutter"}},{action:{unassign:"woodcutter"}},{ticks:11}]},
  {name:"optimize_distributes_jobs_round_robin",setup:{...censusBase,jobs:{woodcutter:2,scholar:1}},prepare(g){g.village.sim.kittens[0].skills.woodcutter=900;g.village.sim.kittens[2].skills.scholar=900;},steps:[{action:{make_leader:0}},{action:"optimize_jobs"},{ticks:11}]},
  {name:"theocracy_rejected_leader_retains_reference",setup:{...censusBase,techs:["civil","theology"],policies:["theocracy","republic"],jobs:{woodcutter:1,priest:1}},prepare(g){g.village.sim.kittens[1].rank=2;},steps:[{action:{make_leader:1}},{ticks:1},{action:{make_leader:2},succeeds:false},{ticks:10},{action:{unassign_kitten:1}},{action:"remove_leader"}]},
  {name:"theocracy_demotes_after_individual_unassignment",setup:{...censusBase,techs:["civil","theology"],policies:["theocracy","republic"],jobs:{priest:1,woodcutter:2}},prepare(g){g.village.sim.kittens[2].rank=2;},steps:[{action:{make_leader:2}},{action:{unassign_kitten:2}},{ticks:11}]},
  {name:"leader_death_and_newborn_ids",setup:{buildings:{hut:2},techs:["civil"],kittens:3,resources:{catnip:0},jobs:{woodcutter:1}},steps:[{action:{make_leader:2}},{ticks:1},{action:{favorite:2},succeeds:false},{ticks:51},{ticks:150}]},
  {name:"individual_promotion_resource_checks",setup:{...censusBase,resources:{catnip:5000,gold:25}},prepare(g){g.village.sim.kittens[0].exp=499.99;g.village.sim.kittens[1].exp=500;g.village.sim.kittens[2].exp=500;},steps:[{action:{promote:0},succeeds:false},{action:{promote:1}},{action:{promote:2},succeeds:false},{ticks:1}]},
  {name:"bulk_promotions_prioritize_engineer_tiers",setup:{...censusBase,buildings:{...censusBase.buildings,factory:1},techs:["civil","mechanization"],jobs:{engineer:1},resources:{catnip:5000,gold:180}},prepare(g){for(const kitten of g.village.sim.kittens)kitten.exp=100000;g.village.sim.kittens[2].engineerSpeciality='eludium';g.workshop.getCraft('eludium').value=1;},steps:[{action:{make_leader:0}},{action:"promote_all"}]},
  {name:"bulk_promotion_repetition_limit",setup:censusBase,prepare(g){for(const kitten of g.village.sim.kittens)kitten.exp=1e12;},steps:[{action:{make_leader:0}},{action:"promote_repeatedly"},{action:"promote_repeatedly"}]},
  {name:"scientist_leader_research_and_upgrade_prices",setup:{...censusBase,techs:["civil","mining"]},prepare(g){setTrait(g,0,'scientist');},steps:[{action:{make_leader:0}},{action:{research:"calendar"}},{action:upgrade("mineralAxes")},{ticks:11}]},
  {name:"engineer_leader_crafting",setup:censusBase,prepare(g){setTrait(g,0,'engineer');},steps:[{action:{make_leader:0}},{action:{craft:["beam",1]}},{action:{craft:["slab",1]}}]},
  {name:"anarchy_blocks_census_government",setup:{...censusBase,challenges:["anarchy"]},steps:[{action:{make_leader:0},succeeds:false},{action:{promote:0},succeeds:false},{action:{favorite:0}},{ticks:11}]},
  {name:"autocracy_leader_production",setup:{...censusBase,policies:["authocracy"],jobs:{woodcutter:2}},prepare(g){g.village.sim.kittens[2].rank=1;},steps:[{action:{make_leader:2}},{ticks:1},{ticks:10}]},
  {name:"republic_shares_leader_bonus",setup:{...censusBase,policies:["republic"],jobs:{woodcutter:2}},prepare(g){g.village.sim.kittens[0].rank=3;},steps:[{action:{make_leader:0}},{ticks:1},{ticks:10}]},
);
const policy=id=>({purchase:{policy:id}});
const policyBase={buildings:{field:100,hut:2,library:2,workshop:1},techs:["writing","philosophy","engineering","currency","theology"],resources:{catnip:5000,culture:1e7,science:1e7,wood:10000,minerals:10000,iron:10000,coal:10000,titanium:10000,plate:10000,concrate:1000,blueprint:1000}};
const unlockPolicies=(g,...names)=>{for(const name of names)g.science.getPolicy(name).unlocked=true;};
definitions.push(
  {name:"policy_liberty_mutual_exclusion_and_cache_phase",setup:policyBase,steps:[{action:policy("liberty")},{action:policy("tradition"),succeeds:false},{action:policy("liberty"),succeeds:false},{ticks:1},{ticks:1},{ticks:4},{ticks:5}]},
  {name:"policy_tradition_monarchy_and_factory_unlocks",setup:{...policyBase,techs:[...policyBase.techs,"mechanization"]},steps:[{action:policy("tradition")},{action:policy("monarchy")},{action:policy("authocracy"),succeeds:false},{ticks:1},{action:{build:"factory"}},{action:policy("liberalism")},{action:policy("fascism"),succeeds:false},{ticks:1},{ticks:5}]},
  {name:"policy_socialism_scientific_communism_one_workshop",setup:policyBase,prepare(g){unlockPolicies(g,"socialism");},steps:[{action:policy("socialism")},{action:policy("scientificCommunism")},{ticks:1},{ticks:5}]},
  {name:"policy_socialism_scientific_communism_two_workshops",setup:{...policyBase,buildings:{...policyBase.buildings,workshop:2}},prepare(g){unlockPolicies(g,"socialism");},steps:[{action:policy("socialism")},{action:policy("scientificCommunism"),succeeds:false}]},
  {name:"policy_diplomacy_astronomy_unlock_signal",setup:{...policyBase,resources:{...policyBase.resources,manuscript:65}},prepare(g){unlockPolicies(g,"diplomacy");},steps:[{action:policy("diplomacy")},{action:policy("knowledgeSharing"),succeeds:false},{action:{research:"astronomy"}},{action:policy("knowledgeSharing")},{action:policy("culturalExchange"),succeeds:false},{ticks:1},{ticks:5}]},
  {name:"policy_environment_ecology_unlock_signal",setup:{...policyBase,techs:[...policyBase.techs,"combustion"]},prepare(g){unlockPolicies(g,"environmentalism");},steps:[{action:policy("environmentalism")},{action:policy("conservation"),succeeds:false},{action:{research:"ecology"}},{action:policy("conservation")},{action:policy("openWoodlands"),succeeds:false},{ticks:1},{ticks:5}]},
  {name:"policy_fake_bought_prices",setup:policyBase,prepare(g){g.globalEffectsCached.policyFakeBought=2;},steps:[{action:policy("liberty")},{action:policy("republic")}]},
  {name:"policy_theocracy_without_leader",setup:policyBase,prepare(g){unlockPolicies(g,"theocracy");},steps:[{action:policy("theocracy")},{ticks:1},{ticks:5}]},
  {name:"policy_theocracy_wrong_leader_job",setup:{...policyBase,kittens:1,techs:[...policyBase.techs,"civil"]},prepare(g){unlockPolicies(g,"theocracy");g.village.makeLeader(g.village.sim.kittens[0]);},steps:[{action:policy("theocracy"),succeeds:false}]},
  {name:"policy_transkittenism_ai_level_guard",setup:{...policyBase,buildings:{...policyBase.buildings,aiCore:1},resources:{...policyBase.resources,gflops:Math.exp(15)}},prepare(g){unlockPolicies(g,"transkittenism");g.calculateAllEffects();},steps:[{action:policy("transkittenism"),succeeds:false}]},
  {name:"policy_cryochamber_extraction_once",setup:{...policyBase,resources:{...policyBase.resources,manpower:10000}},prepare(g){unlockPolicies(g,"cryochamberExtraction","terraformingInsight");},steps:[{action:policy("cryochamberExtraction")},{action:policy("cryochamberExtraction"),succeeds:false},{action:policy("terraformingInsight"),succeeds:false}]},
  {name:"policy_upfront_payment_exact_cost",setup:{...policyBase,pacts:{pactOfCleansing:2},resources:{...policyBase.resources,necrocorn:5}},prepare(g){unlockPolicies(g,"upfrontPayment");},steps:[{action:policy("upfrontPayment")}]},
  {name:"policy_upfront_payment_insufficient_extra_cost",setup:{...policyBase,pacts:{pactOfCleansing:2},resources:{...policyBase.resources,necrocorn:4.99}},prepare(g){unlockPolicies(g,"upfrontPayment");},steps:[{action:policy("upfrontPayment"),succeeds:false}]},
  {name:"policy_upfront_payment_fractured_pacts",setup:{...policyBase,pacts:{pactOfCleansing:2,fractured:1},resources:{...policyBase.resources,necrocorn:1}},prepare(g){unlockPolicies(g,"upfrontPayment");},steps:[{action:policy("upfrontPayment")}]},
  {name:"policy_autocracy_industrial_leader_and_daily_cache",setup:{...censusBase,buildings:{...censusBase.buildings,smelter:1,mint:1},policies:["authocracy"],calendar:{day:0.9}},prepare(g){g.village.sim.kittens[0].rank=5;g.village.makeLeader(g.village.sim.kittens[0]);},steps:[{ticks:1},{ticks:5},{action:{build:"hut"}},{action:{sell:"hut"}},{ticks:5}]},
);
const workshopBase={buildings:{field:100,hut:4,library:2,workshop:2,factory:4},techs:['mechanization','civil'],kittens:4,jobs:{engineer:4},resources:{catnip:5000,wood:10000,minerals:10000,iron:10000,coal:10000,gold:1000,science:1000}};
definitions.push(
  {name:'workshop_capacity_caches_and_phase',setup:{buildings:{field:20,hut:1,library:2,workshop:1},resources:{catnip:1000,manuscript:100.9,compedium:1000,tanker:2}},steps:[{ticks:1},{ticks:1},{ticks:4},{ticks:1},{action:{craft:['manuscript',1]},succeeds:false},{ticks:5}]},
  {name:'workshop_iron_will_compendium_cap',setup:{buildings:{library:2,workshop:1},resources:{compedium:100000}},steps:[{ticks:1},{ticks:1},{ticks:5}]},
  {name:'workshop_tradition_manuscript_effect',setup:{buildings:{library:2,workshop:1},policies:['tradition'],resources:{manuscript:1000}},steps:[{ticks:1},{ticks:1},{ticks:5}]},
  {name:'engineer_specialties_rank_skill_assignment_and_cache',setup:{...workshopBase,upgrades:['register']},prepare(g){const cats=g.village.sim.kittens;for(let i=0;i<cats.length;i++){cats[i].rank=i%2;cats[i].skills.engineer=i<2?200:100;}g.village.makeLeader(cats[0]);},steps:[{action:{assign_engineer:'beam'}},{action:{assign_engineer:'beam'}},{action:{assign_engineer:'slab'}},{action:{assign_engineer:'wood'}},{action:{assign_engineer:'wood'},succeeds:false},{ticks:1},{ticks:1},{ticks:9},{action:{unassign_engineer:'beam'}},{action:{unassign_engineer:'beam'}},{action:{unassign_engineer:'beam'},succeeds:false},{ticks:10}]},
  {name:'engineer_specialties_without_register',setup:workshopBase,steps:[{action:{assign_engineer:'beam'}},{action:{assign_engineer:'beam'}},{action:{unassign_engineer:'beam'}},{ticks:11}]},
  {name:'engineers_require_mechanization_and_idle_workers',setup:{buildings:{workshop:1}},steps:[{action:{assign_engineer:'beam'},succeeds:false},{action:{unassign_engineer:'beam'},succeeds:false}]},
  {name:'engineers_storage_limited_preserves_progress',setup:{...workshopBase,resources:{catnip:5000}},prepare(g){for(const cat of g.village.sim.kittens.slice(0,2))cat.engineerSpeciality='plate';Object.assign(g.workshop.getCraft('plate'),{value:2,progress:1.1});},steps:[{ticks:1},{ticks:1},{ticks:10}]},
  {name:'engineers_neural_networks_and_holy_genocide',setup:{...workshopBase,upgrades:['neuralNetworks'],transcendence:{holyGenocide:50}},prepare(g){for(const cat of g.village.sim.kittens.slice(0,2)){cat.engineerSpeciality='beam';cat.skills.engineer=10000;}Object.assign(g.workshop.getCraft('beam'),{value:2,progress:0.9999});},steps:[{ticks:1},{ticks:1},{ticks:10}]},
  {name:'engineers_order_wood_then_beam_and_partial_materials',setup:{...workshopBase,resources:{...workshopBase.resources,wood:0}},prepare(g){const cats=g.village.sim.kittens;cats[0].engineerSpeciality='wood';cats[1].engineerSpeciality='beam';for(const id of ['wood','beam'])Object.assign(g.workshop.getCraft(id),{value:1,progress:0.9999});},steps:[{ticks:1},{ticks:1},{ticks:10}]},
);
for(const manuscripts of [0,100,1000000,1e9,1e50])definitions.push({name:`workshop_manuscript_faith_cap_${manuscripts}`,setup:{buildings:{library:2,workshop:1,temple:1},policies:['lizardRelationsPriests'],resources:{manuscript:manuscripts}},steps:[{ticks:1},{ticks:1},{ticks:5}]});
for(const recipe of catalog.crafts)definitions.push({
  name:`engineers_recipe_${recipe.name}`,setup:workshopBase,
  prepare(g){const craft=g.workshop.getCraft(recipe.name);Object.assign(craft,{unlocked:true,value:2,progress:0.9999});for(const price of g.workshop.getCraftPrice(craft))g.resPool.get(price.name).value=Math.max(g.resPool.get(price.name).value,price.val*10);for(const cat of g.village.sim.kittens.slice(0,2))cat.engineerSpeciality=recipe.name;},
  steps:[{ticks:1},{ticks:1},{ticks:10}],
});
for(const settled of [false,true])for(const advanced of [false,true])definitions.push({
  name:`refine_pricing_and_ratio_${settled}_${advanced}`,
  setup:{buildings:{workshop:2,...settled?{hut:1}:{}},upgrades:advanced?['advancedRefinement']:[],policies:['sharkRelationsBotanists','clearCutting'],resources:{catnip:advanced?5050:10100}},
  steps:[{action:'refine'},{action:'refine_batch'},{action:'refine',succeeds:false},{ticks:1},{ticks:5}],
});
const enqueue=(target,amount={count:1})=>({enqueue:{target,amount}});
const queueBase={buildings:{field:100,hut:2,library:2,workshop:1},techs:['calendar'],resources:{catnip:5000,wood:10000,minerals:10000,science:10000,culture:10000}};
definitions.push(
  {name:'queue_fill_merge_capacity_and_timer_phase',setup:{resources:{catnip:1000}},steps:[{ticks:1},{action:enqueue({building:'field'},'fill')},{action:enqueue({building:'field'}),succeeds:false},{ticks:1},{ticks:9},{ticks:1},{ticks:10},{ticks:1}]},
  {name:'queue_wait_then_manual_gather',setup:{resources:{catnip:9}},steps:[{ticks:1},{action:enqueue({building:'field'})},{ticks:1},{action:'gather'},{ticks:9},{ticks:1}]},
  {name:'queue_reorder_remove_and_bounds',setup:queueBase,steps:[{action:enqueue({building:'field'},{count:2})},{action:enqueue({building:'hut'})},{action:{move_queued:{index:0,direction:'later'}}},{action:{remove_queued:{index:1,count:1}}},{action:{move_queued:{index:1,direction:'earlier'}}},{action:{move_queued:{index:0,direction:'earlier'}},succeeds:false},{action:{remove_queued:{index:0,count:2}},succeeds:false},{action:{remove_queued:{index:99,count:1}},succeeds:false},{ticks:1},{ticks:10}]},
  {name:'queue_research_drops_after_manual_purchase',setup:queueBase,steps:[{action:enqueue({research:'agriculture'},'fill')},{action:enqueue({research:'agriculture'}),succeeds:false},{action:{research:'agriculture'}},{ticks:1}]},
  {name:'queue_research_after_last_library_sold',setup:{...queueBase,buildings:{...queueBase.buildings,library:1}},steps:[{action:enqueue({research:'agriculture'})},{action:{sell:'library'}},{ticks:1}]},
  {name:'queue_accepts_new_research_without_a_library',setup:{...queueBase,buildings:{...queueBase.buildings,library:1}},steps:[{action:{sell:'library'}},{action:enqueue({research:'agriculture'})},{ticks:1}]},
  {name:'queue_policy_conflict_and_purchase_without_confirmation',setup:{...queueBase,techs:['calendar','writing']},steps:[{action:enqueue({purchase:{policy:'liberty'}})},{action:enqueue({purchase:{policy:'tradition'}})},{ticks:1},{ticks:10}]},
  {name:'queue_blocked_theocracy_leader_is_skipped',setup:{...queueBase,techs:['civil'],kittens:1},prepare(g){g.science.getPolicy('theocracy').unlocked=true;g.village.makeLeader(g.village.sim.kittens[0]);g.resPool.get('culture').value=200000;},steps:[{action:enqueue({purchase:{policy:'theocracy'}})},{ticks:1}]},
  {name:'queue_locked_source_rejected',setup:{},steps:[{action:enqueue({research:'calendar'}),succeeds:false}]},
  {name:'queue_shared_id_merges_into_original_group',setup:queueBase,prepare(g){g.bld.get('brewery').unlocked=true;g.science.get('brewery').unlocked=true;},steps:[{action:enqueue({research:'brewery'})},{action:enqueue({building:'brewery'})},{ticks:1},{ticks:10}]},
  {name:'queue_shared_id_single_purchase_does_not_merge',setup:queueBase,prepare(g){g.bld.get('brewery').unlocked=true;g.science.get('brewery').unlocked=true;},steps:[{action:enqueue({building:'brewery'})},{action:enqueue({research:'brewery'}),succeeds:false}]},
  {name:'queue_upgrade_wait_and_research',setup:queueBase,steps:[{action:enqueue({purchase:{upgrade:'mineralAxes'}})},{ticks:1},{ticks:10}]},
  {name:'queue_eta_engineer_output_and_consumption',setup:{...queueBase,buildings:{...queueBase.buildings,factory:1},techs:['mechanization'],kittens:1,jobs:{engineer:1},resources:{catnip:5000,wood:30}},prepare(g){const cat=g.village.sim.kittens[0];cat.engineerSpeciality='wood';g.workshop.getCraft('wood').value=1;},steps:[{action:enqueue({building:'library'})},{ticks:1},{ticks:10}]},
  {name:'workshop_hunting_capacity_on_leaving_iron_will',setup:{buildings:{workshop:1},techs:[],upgrades:['compositeBow','bolas','huntingArmor'],resources:{wood:1000,catnip:1000}},steps:[{ticks:1},{action:{build:'hut'}},{ticks:1},{ticks:5},{action:{sell:'hut'}},{ticks:5}]},
);
const stageBase={buildings:{field:100,hut:2,workshop:1},techs:['ecology','electronics','robotics','advExogeology'],resources:{catnip:5000,wood:1e7,minerals:1e7,titanium:1e7,concrate:1e5,steel:1e5,microchip:1e5,iron:1e7,eludium:1e6,kerosene:1e6,blueprint:1e6,starchart:1e7,beam:1e7,slab:1e7,parchment:1e6,culture:1e7}};
const stage=(building,stage)=>({set_stage:{building,stage}});
const buildBatch=(building,amount)=>({build_batch:{building,amount}});
const sellBatch=(building,amount)=>({sell_batch:{building,amount}});
for(const building of ['library','pasture','aqueduct','warehouse','amphitheatre'])for(const season of [1,3])definitions.push({
  name:`stage_transition_${building}_${season}`,setup:{...stageBase,buildings:{...stageBase.buildings,[building]:3},calendar:{season}},
  steps:[{action:stage(building,1)},{ticks:1},{action:buildBatch(building,{count:3})},{ticks:5},...building==='warehouse'?[{action:{toggle:building}},{ticks:5},{action:{toggle:building}}]:[],{action:stage(building,0)},{ticks:1},{action:buildBatch(building,{count:2})},{ticks:5}],
});
definitions.push(
  {name:'stages_require_unlocked_targets',setup:{buildings:{library:1,hut:1}},steps:[{action:stage('library',1),succeeds:false},{action:stage('library',0),succeeds:false},{action:stage('hut',1),succeeds:false}]},
  {name:'stage_zero_owned_and_queue_labels',setup:{...stageBase,buildings:{...stageBase.buildings,library:0}},steps:[{action:enqueue({building:'library'})},{action:stage('library',1)},{ticks:1},{action:stage('library',0)},{ticks:10}]},
  {name:'building_batch_partial_affordability',setup:{buildings:{field:0},resources:{catnip:30}},steps:[{action:buildBatch('field',{count:10})},{action:buildBatch('field',{count:0}),succeeds:false},{action:buildBatch('field','all'),succeeds:false},{ticks:6},{action:sellBatch('field','all')},{ticks:1}]},
  {name:'building_batch_housing_and_callback_phase',setup:{buildings:{field:100,workshop:1},policies:['liberty','authocracy'],resources:{wood:1e7,catnip:5000}},steps:[{ticks:1},{action:buildBatch('hut',{count:10})},{ticks:1},{ticks:4},{action:sellBatch('hut',{count:5})},{ticks:1},{action:sellBatch('hut','all')},{ticks:5}]},
  {name:'building_batch_steamworks_switches_and_automation',setup:{buildings:{workshop:1,steamworks:0,mine:2},upgrades:['factoryAutomation','deepMining'],resources:{wood:1e7,minerals:1e7,steel:1e7,gear:1e7,blueprint:1e7}},steps:[{action:buildBatch('steamworks',{count:3})},{ticks:1},{action:{toggle:'steamworks'}},{action:buildBatch('steamworks',{count:2})},{ticks:5},{action:{automate:'steamworks'}},{ticks:5},{action:sellBatch('steamworks','all')},{ticks:1}]},
  {name:'automation_rejects_missing_controls_and_buildings',setup:{buildings:{field:1}},steps:[{action:{automate:'field'},succeeds:false},{action:{automate:'steamworks'},succeeds:false}]},
  {name:'craft_shortcuts_scale_fixed_minimum_and_percentage',setup:{buildings:{workshop:2},resources:{wood:1750000}},steps:[{action:{craft_batch:{craft:'beam',amount:'small'}}},{action:{craft_batch:{craft:'beam',amount:'medium'}}},{action:{craft_batch:{craft:'beam',amount:'large'}}},{action:{craft_batch:{craft:'beam',amount:'all'}}},{action:{craft_batch:{craft:'beam',amount:'small'}},succeeds:false},{ticks:1}]},
  {name:'craft_shortcuts_keep_minimum_when_resources_are_low',setup:{buildings:{workshop:1},resources:{wood:1750}},steps:[{action:{craft_batch:{craft:'beam',amount:'medium'}},succeeds:false},{action:{craft_batch:{craft:'beam',amount:'large'}},succeeds:false},{action:{craft_batch:{craft:'beam',amount:'small'}}},{action:{craft_batch:{craft:'beam',amount:'all'}}}]},
  {name:'craft_shortcuts_wood_and_winter_food_cache',setup:{buildings:{field:40,hut:2,workshop:1},kittens:2,resources:{catnip:5000},calendar:{season:3}},steps:[{ticks:1},{action:{craft_batch:{craft:'wood',amount:'small'}}},{ticks:24},{action:{craft_batch:{craft:'wood',amount:'all'}}},{ticks:1}]},
);
const converters=[
  {building:'smelter',inputs:{wood:0.05,minerals:0.1},upgrades:['coalFurnace','goldOre','nuclearSmelters']},
  {building:'biolab',inputs:{catnip:1},upgrades:['biofuel','gmo','petri']},
  {building:'calciner',inputs:{minerals:1.5,oil:0.024,coal:1,iron:1},upgrades:['oxidation','steelPlants','rotaryKiln','fluidizedReactors']},
  {building:'accelerator',inputs:{titanium:0.015},upgrades:['lhc','energyRifts']},
  {building:'mint',inputs:{gold:0.005,manpower:0.75},upgrades:['silos']},
  {building:'brewery',inputs:{catnip:1,spice:0.1},policies:['liberalism','communism']},
];
for(const {building,inputs,upgrades=[],policies=[]} of converters)for(const supply of [0,0.5,100])definitions.push({
  name:`industrial_${building}_supply_${supply}`,setup:{buildings:{workshop:3,[building]:3},upgrades,policies,resources:Object.fromEntries(Object.entries(inputs).map(([id,amount])=>[id,amount*3*supply]))},
  steps:[{ticks:1},{ticks:1},{ticks:4},{action:{toggle:building}},{ticks:5},{action:{toggle:building}},{ticks:20}],
});
for(const uranium of [0,0.001,0.01,100])for(const thorium of [0,1])definitions.push({
  name:`industrial_reactor_uranium_${uranium}_thorium_${thorium}`,setup:{buildings:{reactor:3,smelter:2,magneto:2,workshop:1},upgrades:['thoriumReactors','enrichedUranium','coldFusion'],resources:{uranium,thorium,wood:100,minerals:100,oil:100}},
  steps:[{ticks:1},{ticks:5},{action:{automate:'reactor'}},{ticks:1},{ticks:10}],
});
for(const oil of [0,0.05,0.15,1])definitions.push({name:`industrial_magneto_oil_${oil}`,setup:{buildings:{magneto:3,mine:2,workshop:1},upgrades:['deepMining'],resources:{oil}},steps:[{ticks:1},{ticks:1},{ticks:1},{ticks:5}]});
definitions.push(
 {name:'industrial_shared_inputs_and_steel_automation',setup:{buildings:{smelter:3,calciner:4,accelerator:2,biolab:3,mint:2,brewery:3,workshop:3,magneto:2,reactor:1},upgrades:['coalFurnace','goldOre','nuclearSmelters','steelPlants','rotaryKiln','pneumaticPress','biofuel'],resources:{catnip:15,wood:1,minerals:20,coal:1,oil:0.5,gold:0.1,manpower:2,uranium:1,titanium:0.1,spice:1}},steps:[{ticks:1},{ticks:4},{action:{automate:'calciner'}},{ticks:5},{action:{automate:'calciner'}},{ticks:15}]},
 {name:'industrial_steamworks_annual_jam_and_disabled_automation',setup:{techs:['calendar','agriculture'],buildings:{steamworks:3,barn:100,workshop:1},upgrades:['factoryAutomation','pneumaticPress','printingPress','offsetPress','photolithography'],resources:{wood:100000,minerals:100000,iron:100000},calendar:{season:3,day:99.8}},steps:[{ticks:1},{ticks:1},{ticks:1},{action:{automate:'steamworks'}},{ticks:10},{action:{automate:'steamworks'}},{ticks:1}]},
 {name:'industrial_low_energy_production_penalties',setup:{buildings:{magneto:1,reactor:1,smelter:3,mine:2,factory:20,workshop:1},upgrades:['deepMining'],resources:{oil:100,uranium:100,wood:100,minerals:100}},steps:[{ticks:1},{ticks:5},{action:{toggle:'factory'}},{ticks:5}]},
 {name:'industrial_phantom_magnetos',setup:{buildings:{aqueduct:15,magneto:10,mine:3,smelter:2,workshop:1},policies:['lizardRelationsEcologists'],upgrades:['deepMining'],resources:{wood:100,minerals:100,oil:100}},prepare:g=>{g.bld.get('aqueduct').stage=1;g.bld.get('magneto').on=2;g.calculateAllEffects();},steps:[{ticks:1},{ticks:5},{action:{toggle:'magneto'}},{ticks:5},{action:{toggle:'magneto'}},{ticks:5}]},
 {name:'industrial_steamworks_without_workshop_or_recipe_unlock',setup:{buildings:{steamworks:3},upgrades:['factoryAutomation','pneumaticPress'],resources:{wood:1e20,minerals:1e20,iron:1e20}},steps:[{ticks:1},{ticks:5}]},
);
for(const season of [0,1,2,3])definitions.push({
 name:`industrial_solar_farms_season_boundary_${season}`,setup:{buildings:{pasture:4,steamworks:2,mine:2},techs:['ecology'],upgrades:['advancedAutomation','deepMining'],policies:['authocracy','lizardRelationsEcologists'],calendar:{year:4,season,day:99.9}},
 prepare:g=>{g.bld.get('pasture').stage=1;g.bld.get('steamworks').jammed=true;g.calculateAllEffects();},steps:[{ticks:1},{ticks:1},{ticks:5}],
});
const scenarios=[];
for(const definition of definitions) {
  const {game,sandbox}=reference();seed(game,definition.setup);
  if(definition.prepare){definition.prepare(game);game.village.updateResourceProduction();game.updateCaches();}
  const scenario={name:definition.name,initial:native(game),random:0.5,steps:[]};
  for(const step of definition.steps) {
    if(step.ticks!==undefined)for(let tick=0;tick<step.ticks;tick++)game.tick();
    else assert.equal(action(game,sandbox,step.action),step.succeeds??true,`${definition.name} ${JSON.stringify(step.action)}`);
    scenario.steps.push({...step,expected:metrics(game)});
  }
  scenarios.push(scenario);
}
const output=path.join(root,"crates/kitten-core/tests/fixtures/rules-alpha-r3.json");
const data=JSON.stringify({baseline:catalog.baseline,scenarios},null,2)+"\n";
if(process.argv.includes("--check"))assert.equal(fs.readFileSync(output,"utf8"),data);else fs.writeFileSync(output,data);
console.log(`${scenarios.length} population and production scenarios ${process.argv.includes("--check")?"verified":"generated"}.`);
