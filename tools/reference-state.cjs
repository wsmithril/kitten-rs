const { root, kittenId, nextKittenId, tabUnlocks } = require("./reference.cjs");
const fs=require("node:fs"),path=require("node:path");
const catalog = JSON.parse(fs.readFileSync(path.join(root,"crates/kitten-core/data/alpha-r3.json")));
const ids = group => catalog[group].map(row=>row.name);
const resources=ids("resources"), buildings=ids("buildings"), jobs=ids("jobs"), techs=ids("techs");
const seasons=["spring","summer","autumn","winter"];
function queueTarget(row) {
  if(row.type==='embassies')return row.name==='cheapest'?'cheapest_embassy':{embassy:row.name};
  if(row.type==='buildings')return {building:row.name};
  if(row.type==='tech')return {research:row.name};
  const kind={upgrades:'upgrade',policies:'policy',zebraUpgrades:'zebra_upgrade',religion:'religion',zigguratUpgrades:'ziggurat',transcendenceUpgrades:'transcendence',spaceMission:'mission',spaceBuilding:'space',chronoforge:'chronoforge',voidSpace:'void_space'}[row.type];
  if(!kind)throw new Error(`Unsupported reference queue type ${row.type}`);
  return {purchase:{[kind]:row.name}};
}
function groups(g) { return {
  upgrade:g.workshop.upgrades,craft:g.workshop.crafts,policy:g.science.policies,perk:g.prestige.perks,
  religion:g.religion.religionUpgrades,ziggurat:g.religion.zigguratUpgrades,transcendence:g.religion.transcendenceUpgrades,
  pact:g.religion.pactsManager.pacts,mission:g.space.programs,planet:g.space.planets,
  space:g.space.planets.flatMap(planet=>planet.buildings),chronoforge:g.time.chronoforgeUpgrades,
  void_space:g.time.voidspaceUpgrades,challenge:g.challenges.challenges,zebra_upgrade:g.workshop.zebraUpgrades,
}; }
function items(g) {
  const rows=groups(g);
  const flags=(values,field)=>values.filter(row=>row[field]).map(row=>row.name);
  const research=values=>({unlocked:flags(values,'unlocked'),researched:flags(values,'researched')});
  const counted=values=>values.map(row=>({unlocked:!!row.unlocked,count:row.val||0,active:row.on||0}));
  return {
    upgrades:{...research(rows.upgrade),effects:{
      composite_bow_production:g.workshop.get('compositeBow').effects.manpowerJobRatio,
      composite_bow_capacity:g.workshop.get('compositeBow').effects.manpowerMax,
      crossbow_production:g.workshop.get('crossbow').effects.manpowerJobRatio,
      railgun_production:g.workshop.get('railgun').effects.manpowerJobRatio,
      bolas_capacity:g.workshop.get('bolas').effects.manpowerMax,
      hunting_armor_capacity:g.workshop.get('huntingArmor').effects.manpowerMax,
      unicorn_capacity_ratio:g.workshop.get('unicornSelection').effects.unicornsMaxRatio,
      alicorn_capacity:g.workshop.get('alicornStable').effects.alicornMax,
    }},perks:research(rows.perk),zebra_upgrades:research(rows.zebra_upgrade),
    policies:{...research(rows.policy),blocked:flags(rows.policy,'blocked'),cached_effects:rows.policy.map((row,index)=> {
      const effects=row.effects||{},baseline=catalog.policies[index].effects||{};
      const canonical=value=>JSON.stringify(Object.entries(value).sort(([a],[b])=>a.localeCompare(b)));
      return canonical(effects)===canonical(baseline)?null:{...effects};
    })},
    missions:{unlocked:flags(rows.mission,'unlocked'),statuses:rows.mission.map(row=>!row.val?'unlaunched':row.on?'complete':'travelling')},
    crafts:rows.craft.map(row=>({unlocked:!!row.unlocked,storage_limited:!!row.isLimited,progress:row.progress||0})),
    religion:rows.religion.map(row=>({count:row.val||0,active:row.on||0})),transcendence:counted(rows.transcendence),pacts:counted(rows.pact),space:counted(rows.space),void_space:counted(rows.void_space),
    ziggurat:rows.ziggurat.map(row=>({unlocked:!!row.unlocked,count:row.val||0,active:row.on||0,jammed:!!row.jammed})),
    planets:rows.planet.map(row=>({unlocked:!!row.unlocked,reached:!!row.reached,route_days:row.routeDays||0})),
    chronoforge:rows.chronoforge.map(row=>({unlocked:!!row.unlocked,count:row.val||0,active:row.on||0,heat:row.heat||0,delay_ticks:row.delayTicks||0,automation:typeof row.isAutomationEnabled==='boolean'?row.isAutomationEnabled:null})),
    challenges:rows.challenge.map(row=>({unlocked:!!row.unlocked,pending:!!row.pending,active:!!row.active,completions:row.on||0})),
  };
}
function diplomacy(g) {
  const d=g.diplomacy,sharks=d.get('sharks'),amb=g.village.getJob('ambassador');
  const effects=map=>({volume:map.tradeVolume||0,embassy_cap:map.embassyEffectCap||0,blueprint_chance:map.tradeBlueprintChance||0,spice_chance:map.tradeSpiceChance||0,resource_chance:map.tradeNormalResChance||0,culture_consumption:map.cultureConsumptionAmbassadors||0,spice_consumption:map.spiceConsumptionAmbassadors||0});
  return {
    discovered:d.races.filter(row=>row.unlocked).map(row=>row.name),pinned:d.races.filter(row=>row.pinned).map(row=>row.name),
    embassies:d.races.filter(row=>row.embassyPrices).map(row=>row.embassyLevel),
    elders:{energy:d.get('leviathans').energy,remaining_days:d.get('leviathans').duration,auto_pin:!!d.get('leviathans').autoPinned},
    terms:d.get('griffins').buys[0].val===400?{black_sky_iron_will:{free_gold:d.baseGoldCost===0,free_catpower:d.baseManpowerCost===0}}:'standard',
    scribes:{parchment_amount:sharks.sells[1].value,parchment_chance:sharks.sells[1].chance,manuscript_amount:sharks.sells[2].value,manuscript_chance:sharks.sells[2].chance,iron_cost:sharks.buys[0].val},
    spider_kerosene:d.get('spiders').sells.some(row=>row.name==='kerosene'),
    ambassadors:{culture_per_worker:amb.modifiers.cultureConsumptionAmbassadors,spice_per_worker:amb.modifiers.spiceConsumptionAmbassadors,production:effects(g.village.getResProduction()),effective:effects(d.cachedAmbassadorEffects||{})},
    non_random_trades:d.nonRandomTrades,penalty_reset_days:d.nonRandomResetDays,
  };
}
function religion(g) {
  const r=g.religion,p=r.getZU('blackPyramid'),c=r.corruptionCached;
  const clean=value=>Object.fromEntries(Object.entries(value||{}).filter(([key])=>key!=='pyramidRecoveryRatio'));
  const canonical=value=>JSON.stringify(Object.entries(clean(value)).sort(([a],[b])=>a.localeCompare(b)));
  const cached=(rows,baseline)=>rows.map((row,index)=>canonical(row.effects)===canonical(baseline[index].effects)?null:clean(row.effects));
  const before=Object.keys(p.effectsPreDeficit).length?p.effectsPreDeficit:null;
  return {
    visible:!!g.religionTab.visible,worship:r.faith,epiphany:r.faithRatio,transcendence_tier:r.transcendenceTier,
    corruption_progress:r.corruption,corruption:c?{
      base:c.find(row=>row.behavior==='additive')?.value||0,
      existing_multiplier:c.length===4?c[1].value:c.length===3&&c[0].behavior==='multiplicative'?c[0].value:1,
      sorrow_multiplier:c[c.length-2].value,interference_multiplier:c[c.length-1].value,per_tick:c.finalCorruptionPerTick,
    }:null,
    active_holy_genocide:r.activeHolyGenocide,repeatable:r.religionUpgrades.filter(row=>!row.noStackable).map(row=>row.name),
    solar_revolution_cache:r.getRU('solarRevolution').effects.solarRevolutionRatio,
    necrocorn_debt:r.pactsManager.necrocornDeficit,debt_payment_price:r.getPact('payDebt').prices[0].val,
    pyramid_before_debt:before?Object.fromEntries(Object.entries({storage:'pyramidGlobalResourceRatio',production:'pyramidGlobalProductionRatio',faith:'pyramidFaithRatio',space_compendia:'pyramidSpaceCompendiumRatio',yearly:'pyramidPerYearRatio',crafting:'craftRatio',engineers:'UniversalKnowHow',time:'timeRatio',debt_recovery:'deficitRecoveryRatio',black_library:'blackLibraryBonus'}).map(([key,effect])=>[key,before[effect]||0])):null,
    ziggurat_effects:cached(r.zigguratUpgrades,catalog.ziggurat),transcendence_effects:cached(r.transcendenceUpgrades,catalog.transcendence),pact_effects:cached(r.pactsManager.pacts,catalog.pacts),
  };
}
function statistics(g) {
 const s=name=>g.stats.getStat(name).val;
 return {lifetime:{kittens_born:s('totalKittens'),kittens_dead:s('kittensDead'),years:s('totalYears'),resets:s('totalResets'),paragon:s('totalParagon'),observations:s('eventsObserved'),unicorns_sacrificed:s('unicornsSacrificed'),buildings_constructed:s('buildingsConstructed'),clicks:s('totalClicks'),trades:s('totalTrades'),crafts:s('totalCrafts')},current_run:{trades:g.stats.getStatCurrent('totalTrades').val,crafts:g.stats.getStatCurrent('totalCrafts').val}};
}
function appearance(kitten) {
 return {age:kitten.age,fur_color:[null,'dark_brown','golden','black','auburn','white','cream'][kitten.color||0],fur_pattern:[null,'tabby','torbie','calico','spotted'][kitten.variety||0],rarity:[null,'uncommon','rare','exceptional'][kitten.rarity||0]};
}
function nativeKitten(g,kitten) {
 return {...appearance(kitten),id:kittenId(g,kitten),name:kitten.name,surname:kitten.surname,aptitude:kitten.trait.name,rank:kitten.rank,favorite:!!kitten.favorite,job:kitten.job||null,skills:jobs.map(id=>kitten.skills[id]||0),experience:kitten.exp||0,engineer_specialty:kitten.engineerSpeciality||null};
}
function achievements(g) {
 const a=g.achievements;
 return {earned:a.achievements.filter(a=>a.unlocked).map(a=>a.name),stars:a.achievements.filter(a=>a.starUnlocked).map(a=>a.name),badges:a.badges.filter(b=>b.unlocked).map(b=>b.name),visible:!!g.achievementTab.visible,badges_visible:!!a.badgesUnlocked,hourglass_title:a.getBadge('lostDates').title==='⌛'.repeat(5),cheating:!!g.cheatMode,system_shock:!!g.systemShockMode};
}
function native(g) {
  nextKittenId(g);
  const effectNames=new Set(Object.keys(catalog.base_effects));
  for(const manager of [...g.managers,g.village])for(const key of Object.keys(manager.effectsCachedExisting||{}))effectNames.add(key);
  const effects=Object.fromEntries([...effectNames].map(key=>[key,g.getEffect(key)]).filter(([,value])=>value&&Number.isFinite(value)));
  return {
    settings:{iron_will_smelter_safety:!!g.opts.IWSmelter,skip_confirmations:!!g.opts.noConfirm},
    cosmic_radiation:{eligible:!!g.isCMBREnabled,suppressed:!!g.opts.disableCMBR},
    market:{mode:g.opts.hodl?'quoted':'simulated',quote:g.server.bcoinPrice},
    time:(()=>{
      const canonical=value=>JSON.stringify(Object.entries(value||{}).sort(([a],[b])=>a.localeCompare(b)));
      const cached=(rows,base)=>rows.map((row,i)=>canonical(row.effects)===canonical(base[i].effects)?null:{...row.effects});
      return {heat:g.time.heat,accelerated:!!g.time.isAccelerated,last_update_ms:g.time.timestamp>0?g.time.timestamp:null,pause_started_ms:g.pauseTimestamp>0?g.pauseTimestamp:null,redshift_enabled:!!g.opts.enableRedshift,redshift_gflops_enabled:!!g.opts.enableRedshiftGflops,chronoforge_effects:cached(g.time.chronoforgeUpgrades,catalog.chronoforge),void_effects:cached(g.time.voidspaceUpgrades,catalog.void_space),shatter_mode:['sequential','grouped_cycles','legacy_cycles'][g.time.testShatter],temporal_press_price_ratio:g.time.getCFU('temporalPress').priceRatio,cryochamber_limit:g.time.getVSU('cryochambers').limitBuild};
    })(),
    challenges:{reserves:{resources:{...(g.challenges.reserves.reserveResources||{})},kittens:(g.challenges.reserves.reserveKittens||[]).map(kitten=>nativeKitten(g,kitten)),cryochambers:g.challenges.reserves.reserveCryochambers||0},effects:g.challenges.challenges.map((row,i)=>JSON.stringify(Object.entries(row.effects||{}).sort())===JSON.stringify(Object.entries(catalog.challenges[i].effects||{}).sort())?null:{...row.effects})},
    space:{hashing:(()=>{
      const e=g.space.getBuilding('entangler').effects;
      return {accumulated:e.hashrate||0,level:e.hashRateLevel||0,next_threshold:e.nextHashLevelAt>0?(Number.isFinite(e.nextHashLevelAt)?{finite:e.nextHashLevelAt}:'overflow'):null,progress:e.hrProgress||0};
    })(),building_effects:catalog.space.map(base=>{
      const clean=value=>Object.fromEntries(Object.entries(value||{}).filter(([key])=>base.name!=='entangler'||!['hashrate','hashRateLevel','nextHashLevelAt','hrProgress'].includes(key)).map(([key,amount])=>[key,Number.isFinite(amount)?amount:0]));
      const canonical=value=>JSON.stringify(Object.entries(clean(value)).sort(([a],[b])=>a.localeCompare(b)));
      const effects=clean(g.space.getBuilding(base.name).effects);
      return canonical(effects)===canonical(base.effects)?null:effects;
    })},
    statistics:statistics(g),achievements:achievements(g),religion:religion(g),diplomacy:diplomacy(g),run_origin:g.startedWithoutChronospheres?'fresh':'inherited',
    resources:resources.map(id=>{const row=g.resPool.get(id);return {
      amount:row.value,capacity:row.maxValue?row.maxValue:null,rate:row.perTickCached||0,
      conversion_rate:g.getResourcePerTickConvertion(id),job_production:g.village.resourceProduction?.[id]||0,unlocked:!!row.unlocked,
    };}),
    buildings:buildings.map(id=>{const row=g.bld.get(id);return {
      count:row.val,active:row.on,unlocked:!!row.unlocked,available:!!g.bld.isUnlockable(row),stage:row.stage||0,
      unlocked_stages:(row.stages||[]).flatMap((stage,index)=>stage.stageUnlocked?[index]:[]),
      conversion:1,automation:typeof row.isAutomationEnabled==='boolean'?row.isAutomationEnabled:null,jammed:!!row.jammed,
      effects:Object.fromEntries(Object.entries((row.stages?row.stages[row.stage||0].effects:row.effects)||{}).filter(([,value])=>Number.isFinite(value))),
    };}),
    research:{unlocked:techs.filter(id=>g.science.get(id).unlocked),researched:techs.filter(id=>g.science.get(id).researched)},
    village:{
      loadouts:{entries:g.village.loadoutController.loadouts.map(row=>{
        const title=row.title||'';
        return {title:Array.from({length:title.length},(_,index)=>title.charCodeAt(index)),
          jobs:Object.values(row.jobs||{}).map(job=>({job:job.name,weight:job.value})),
          engineers:Object.values(row.engineerJobs||{}).map(job=>({craft:job.craft,weight:job.value})),
          leader:row.leaderTrait?{aptitude:row.leaderTrait.name,job:row.leaderJob||null}:null,
          pinned:!!row.pinned,origin:row.isDefault?'default':'custom'};
      }),selected:(()=>{const i=g.village.loadoutController.loadouts.findIndex(row=>row.lastSelected);return i<0?null:i;})()},
      had_hunters:!!g.village.sim.hadKittenHunters,
      fauna:g.village.map.biomes.filter(row=>row.fauna?.length).map(row=>row.name),
      food_advisor_rate:g.winterCatnipPerTick,
      base_housing_limit:g.village.maxKittens||0,housing_limit:g.village.sim.maxKittens,happiness:g.village.happiness,
      next_kitten_id:nextKittenId(g),leader:g.village.leader?{[g.village.leader.isLeader?'appointed':'retained']:kittenId(g,g.village.leader)}:'vacant',
      kittens:g.village.sim.kittens.map(kitten=>nativeKitten(g,kitten)),
      growth_progress:g.village.sim.nextKittenProgress,death_timeout:g.village.deathTimeout,dead_kittens:g.deadKittens,
      unlocked_jobs:jobs.filter(id=>g.village.getJob(id).unlocked),
      engineer_production:catalog.crafts.map(craft=>g.village.getResProduction()['ES'+craft.name]||0),
    },
    workshop_capacities:{oil:g.workshop.effectsBase.oilMax,science:g.workshop.effectsBase.scienceMax,culture:g.workshop.effectsBase.cultureMax,faith:g.workshop.effectsBase.faithMax},
    queue:{sources:Object.keys(g.time.queue.queueSources).filter(key=>g.time.queue.queueSources[key]),capacity:g.time.queue.cap,
      entries:g.time.queue.queueItems.map(row=>({target:queueTarget(row),count:row.value||1}))},
    items:items(g),effects,unlocked_tabs:tabUnlocks(g),
    pollution:{housing_price_penalty:g.bld.effectsBase.hutFakeBought,amount:g.bld.cathPollution,per_tick:g.bld.cathPollutionPerTick,effects:{
      catnip_ratio:g.bld.pollutionEffects.catnipPollutionRatio,happiness:g.bld.pollutionEffects.pollutionHappines,
      arrival_slowdown:g.bld.pollutionEffects.pollutionArrivalSlowdown,solar_revolution_ratio:g.bld.pollutionEffects.solarRevolutionPollution,
      dissipation_ratio:g.bld.pollutionEffects.pollutionDissipationRatio,
    }},
    energy:{production:g.resPool.energyProd||0,consumption:g.resPool.energyCons||0},iron_will:g.ironWill,karma_kittens:g.karmaKittens,karma_zebras:g.karmaZebras||0,
    calendar:{crypto_price:g.calendar.cryptoPrice,cycle:['charon','umbra','yarn','helios','cath','redmoon','dune','piscine','terminus','kairo'][g.calendar.cycle],time_offset_years:g.time.flux,cycle_year:g.calendar.cycleYear,festival_days:g.calendar.festivalDays,year:g.calendar.year,season:seasons[g.calendar.season],day:g.calendar.day,weather:g.calendar.weather},
    ticks:g.ticks,model_timer_phase:(()=>{const phase=g.timer.handlers.find(row=>row.frequency===50).phase;return phase===0?0:(51-phase)%50;})(),paused:!!g.isPaused,observe_remaining:g.calendar.observeRemainingTime,
  };
}
function metrics(g) {
  const full=native(g);
  const selected=resources;
  return {
    resources:Object.fromEntries(selected.map(id=>[id,g.resPool.get(id).value])),
    capacities:Object.fromEntries(selected.map(id=>[id,g.resPool.get(id).maxValue||0])),
    rates:Object.fromEntries(selected.map(id=>[id,g.resPool.get(id).perTickCached||0])),
    conversion_rates:Object.fromEntries(selected.map(id=>[id,g.getResourcePerTickConvertion(id)])),
    buildings:full.buildings.map(row=>row.count),active_buildings:full.buildings.map(row=>row.active),building_unlocked:full.buildings.map(row=>row.unlocked),
    diplomacy:full.diplomacy,statistics:full.statistics,achievements:full.achievements,
    leader:full.village.leader,next_kitten_id:full.village.next_kitten_id,used_cryochambers:full.items.void_space[catalog.void_space.findIndex(row=>row.name==='usedCryochambers')],
    workshop_capacities:full.workshop_capacities,engineer_production:full.village.engineer_production,queue:full.queue,
    food_advisor_rate:full.village.food_advisor_rate,
    building_stages:full.buildings.map(row=>row.stage),building_automation:full.buildings.map(row=>row.automation),building_jammed:full.buildings.map(row=>row.jammed),
    queue_eta:g.time.queue.getFirstItemEtaDay()[1]?g.time.queue.getFirstItemEtaDay()[0]:null,
    crafted_resources:Object.fromEntries(catalog.crafts.map(craft=>[craft.name,g.resPool.get(craft.name).value])),
    housing:full.village.housing_limit,happiness:full.village.happiness,free_kittens:g.village.getFreeKittens(),
    job_production:Object.fromEntries(selected.map(id=>[id,g.village.getResProduction()[id]||0])),
    pollution_effects:full.pollution.effects,death_timeout:full.village.death_timeout,dead_kittens:full.village.dead_kittens,
    researched:techs.map(id=>g.science.get(id).researched),kittens:full.village.kittens,kitten_progress:full.village.growth_progress,
    pollution:full.pollution.amount,pollution_per_tick:full.pollution.per_tick,
    energy_production:full.energy.production,energy_consumption:full.energy.consumption,
    ticks:full.ticks,calendar:full.calendar,items:{upgrades:full.items.upgrades,perks:full.items.perks,policies:full.items.policies,zebra_upgrades:full.items.zebra_upgrades,missions:full.items.missions,crafts:full.items.crafts},research:full.research,unlocked_jobs:full.village.unlocked_jobs,
  };
}
function seed(g,setup={}) {
  for(const [id,count]of Object.entries(setup.buildings||{})) {
    const row=g.bld.get(id);Object.assign(row,{val:count,on:count,unlocked:true,unlockable:true});
    if(row.unlocks)g.unlock(row.unlocks);if(count&&row.breakIronWill)g.ironWill=false;
  }
  for(const id of setup.techs||[]) {const row=g.science.get(id);row.researched=true;row.unlocked=true;if(row.unlocks)g.unlock(row.unlocks);}
  for(const id of setup.upgrades||[]) {const row=g.workshop.get(id);row.unlocked=true;g.workshop.unlock(row);}
  for(const [id,count]of Object.entries(setup.embassies||{}))g.diplomacy.get(id).embassyLevel=count;
  for(const id of setup.races||[])g.diplomacy.get(id).unlocked=true;
  for(const [id,count]of Object.entries(setup.transcendence||{})) {Object.assign(g.religion.getTU(id),{val:count,on:count});if(id==="holyGenocide")g.religion.activeHolyGenocide=count;}
  for(const [id,count]of Object.entries(setup.religion_upgrades||{}))Object.assign(g.religion.getRU(id),{val:count,on:count});
  for(const [id,count]of Object.entries(setup.ziggurat||{}))Object.assign(g.religion.getZU(id),{val:count,on:count,unlocked:true});
  if(setup.religion)Object.assign(g.religion,setup.religion);
  if(setup.debt!==undefined)g.religion.pactsManager.necrocornDeficit=setup.debt;
  for(const id of setup.policies||[]) {const row=g.science.getPolicy(id);row.researched=true;row.unlocked=true;}
  for(const [id,count]of Object.entries(setup.pacts||{}))Object.assign(g.religion.getPact(id),{val:count,on:count});
  for(const id of setup.perks||[]) {const row=g.prestige.getPerk(id);row.researched=true;}
  for(const [id,count] of Object.entries(setup.challenge_completions||{}))Object.assign(g.challenges.getChallenge(id),{on:count,researched:count>0});
  for(const id of setup.challenges||[])g.challenges.getChallenge(id).active=true;
  for(const [id,amount]of Object.entries(setup.resources||{}))g.resPool.get(id).value=amount;
  for(let i=0;i<(setup.kittens||0);i++)g.village.sim.addKitten();
  if(setup.karma_kittens!==undefined) {g.karmaKittens=setup.karma_kittens;g.updateKarma();}
  if(setup.calendar)Object.assign(g.calendar,setup.calendar);
  if(setup.pollution!==undefined)g.bld.cathPollution=setup.pollution;
  g.calculateAllEffects();
  g.bld.calculatePollutionEffects();
  g.village.maxKittens=Math.floor(g.getEffect("maxKittens"));g.village.sim.maxKittens=g.village.calculateSimMaxKittens();
  for(const [id,count]of Object.entries(setup.jobs||{}))g.village.assignJob(g.village.getJob(id),count);
  g.village.updateHappines();g.village.updateResourceProduction();g.updateCaches();
  for(const row of g.resPool.resources)g.resPool.updateMaxValue(row);
  g.libraryTab.visible=g.bld.get("library").on>0;g.workshopTab.visible=g.bld.get("workshop").on>0;
}
module.exports={catalog,native,metrics,seed,appearance};
