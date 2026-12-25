const { reference, root } = require("./reference.cjs");
const {native}=require("./reference-state.cjs");
const fs = require("node:fs");
const path = require("node:path");
const assert = require("node:assert/strict");

const resources = ["catnip", "wood", "science"];
const buildings = ["field", "hut", "library", "barn"];
const jobs = ["woodcutter", "farmer", "scholar"];
const techs = ["calendar", "agriculture"];
const seasons = ["spring", "summer", "autumn", "winter"];

function snapshot(g) {
  return {
    resources: resources.map(id => g.resPool.get(id).value),
    capacities: resources.map(id => g.resPool.get(id).maxValue),
    buildings: buildings.map(id => g.bld.get(id).val),
    cached_buildings: [g.getEffect("catnipPerTickBase") / 0.125, g.getEffect("maxKittens") / 2, Math.round(g.getEffect("scienceRatio") / 0.1), (g.getEffect("catnipMax") - 5000) / 5000],
    building_unlocked: buildings.map(id => !!g.bld.get(id).unlocked),
    researched: techs.map(id => g.science.get(id).researched),
    kittens: g.village.sim.kittens.map(kitten => ({ job: kitten.job || null, skills: jobs.map(id => kitten.skills[id] || 0) })),
    kitten_progress: g.village.sim.nextKittenProgress,
    death_timeout: g.village.deathTimeout,
    dead_kittens: g.deadKittens,
    calendar: { year: g.calendar.year, season: seasons[g.calendar.season], day: g.calendar.day, weather: g.calendar.weather },
    ticks: g.ticks, paused: !!g.isPaused,
    observe_remaining: g.calendar.observeRemainingTime,
    rates: resources.map(id => g.resPool.get(id).perTickCached),
    job_production: resources.map(id => g.village.getResProduction()[id] || 0),
  };
}

function seed(g, setup = {}) {
  for (const [id, amount] of Object.entries(setup.resources || {})) g.resPool.get(id).value = amount;
  for (const [id, count] of Object.entries(setup.buildings || {})) {
    Object.assign(g.bld.get(id), { val: count, on: count, unlocked: true });
    if (count > 0 && g.bld.get(id).unlocks) g.unlock(g.bld.get(id).unlocks);
  }
  if (setup.calendar) Object.assign(g.calendar, setup.calendar);
  if (g.bld.get("hut").val > 0) g.ironWill = false;
  for (let index = 0; index < (setup.kittens || 0); index++) g.village.sim.addKitten();
  g.calculateAllEffects();
  for (const resource of g.resPool.resources) g.resPool.updateMaxValue(resource);
  g.village.maxKittens = g.getEffect("maxKittens");
  g.village.sim.maxKittens = g.village.maxKittens;
  g.village.updateHappines();
  g.village.updateResourceProduction();
  g.updateCaches();
}

const { action } = require("./reference-actions.cjs");

const definitions = [
  { name: "gather_field_and_season_boundary", steps: [
    { action: "gather", repeat: 10 }, { ticks: 1 }, { action: { build: "field" } }, { ticks: 5 }, { ticks: 995 },
  ] },
  { name: "refinement_and_housing", steps: [
    { action: "gather", repeat: 600 }, { ticks: 1 }, { action: "refine", repeat: 5 }, { ticks: 1 },
    { action: { build: "hut" } }, { ticks: 100 }, { action: { assign: "woodcutter" } }, { ticks: 300 },
  ] },
  { name: "workers_and_arrivals", setup: { buildings: { field: 24, hut: 1 }, resources: { catnip: 500 } }, steps: [
    { ticks: 100 }, { action: { assign: "woodcutter" } }, { ticks: 100 }, { action: { assign: "woodcutter" } },
    { ticks: 600 }, { action: { unassign: "woodcutter" } }, { ticks: 6 },
  ] },
  { name: "starvation_and_cooldown", setup: { buildings: { hut: 1 }, resources: { catnip: 1 }, kittens: 2 }, steps: [
    { ticks: 1 }, { ticks: 25 }, { ticks: 1 }, { ticks: 1 }, { ticks: 100 },
  ] },
  { name: "negative_half_rounding", setup: { buildings: { field: 2, hut: 1 }, kittens: 1 }, steps: [{ ticks: 30 }] },
  { name: "storage_overcap_and_refining", setup: { buildings: { field: 1 }, resources: { catnip: 5000, wood: 200 } }, steps: [
    { action: "gather", repeat: 3 }, { ticks: 3 }, { action: "refine" }, { ticks: 1 },
  ] },
  { name: "pause_preserves_ticks_and_allows_actions", steps: [
    { action: "toggle_pause" }, { action: "gather", repeat: 10 }, { ticks: 100 }, { action: "toggle_pause" }, { ticks: 1 },
    { action: "toggle_pause" }, { action: { build: "field" } }, { ticks: 10 }, { action: "toggle_pause" }, { ticks: 10 },
  ] },
  { name: "warm_weather_after_year_three", setup: { buildings: { field: 10 }, calendar: { year: 3, season: 3, day: 99.8 } }, random: 0.1, steps: [{ ticks: 2 }, { ticks: 10 }] },
  { name: "cold_weather_after_year_three", setup: { buildings: { field: 10 }, calendar: { year: 3, season: 3, day: 99.8 } }, random: 0.2, steps: [{ ticks: 2 }, { ticks: 10 }] },
  { name: "weather_is_normal_through_year_three", setup: { buildings: { field: 10 }, calendar: { year: 2, season: 3, day: 99.8 } }, random: 0.1, steps: [{ ticks: 2 }, { ticks: 10 }] },
  { name: "library_calendar_agriculture_and_barn", setup: { buildings: { field: 24, hut: 1 }, resources: { catnip: 500, wood: 160 }, kittens: 2 }, steps: [
    { ticks: 1 }, { action: { build: "library" } }, { action: { assign: "scholar" } }, { ticks: 1000 },
    { action: { research: "calendar" } }, { ticks: 3000 }, { action: { research: "agriculture" } },
    { action: { assign: "farmer" } }, { ticks: 1 }, { action: { build: "barn" } }, { ticks: 4 }, { ticks: 1 }, { ticks: 1 },
  ] },
  { name: "skill_level_and_skill_decay", setup: { buildings: { field: 24, hut: 1, library: 1 }, resources: { catnip: 500 }, kittens: 1 }, prepare(g) {
    g.village.sim.kittens[0].skills.woodcutter = 99.98;
  }, steps: [{ action: { assign: "woodcutter" } }, { ticks: 12 }, { action: { unassign: "woodcutter" } }, { action: { assign: "scholar" } }, { ticks: 20 }] },
  { name: "insufficient_resources_are_unchanged", steps: [{ action: "refine", succeeds: false }, { action: { build: "field" }, succeeds: false }, { action: { research: "calendar" }, succeeds: false }] },
  { name: "building_price_growth", setup: { resources: { catnip: 1000, wood: 100 } }, steps: [
    { ticks: 1 }, { action: { build: "field" }, repeat: 10 }, { action: { build: "hut" }, repeat: 2 },
    { action: { build: "library" }, repeat: 2 }, { ticks: 6 },
  ] },
  { name: "observe_astronomical_event", setup: { buildings: { library: 1, hut: 1 }, calendar: { day: 0.9 } }, random: 0, steps: [
    { ticks: 1 }, { action: "observe" }, { action: "observe", succeeds: false },
  ] },
  { name: "timeout_auto_observe", setup: { buildings: { library: 1 } }, random: 0.005, prepare(g) { g.calendar.observeRemainingTime = 1; }, steps: [{ ticks: 1 }] },
  { name: "timeout_misses_event", setup: { buildings: { library: 1 } }, prepare(g) { g.calendar.observeRemainingTime = 1; }, steps: [{ ticks: 1 }] },
];

const scenarios = [];
for (const definition of definitions) {
  const { game, sandbox } = reference();
  const random = definition.random ?? 0.5;
  game.rand = ratio => Math.floor(ratio * random);
  seed(game, definition.setup);
  if (definition.prepare) definition.prepare(game);
  const scenario = { name: definition.name, random, initial: native(game), steps: [] };
  for (const step of definition.steps) {
    if (step.ticks !== undefined) {
      for (let i = 0; i < step.ticks; i++) game.tick();
    } else {
      for (let i = 0; i < (step.repeat || 1); i++) {
        assert.equal(action(game, sandbox, step.action), step.succeeds ?? true, `${definition.name}: ${JSON.stringify(step)}`);
      }
    }
    scenario.steps.push({ ...step, expected: snapshot(game) });
  }
  scenarios.push(scenario);
}

const { game } = reference();
const names = list => list.map(item => item.name);
const inventory = {
  baseline: "alpha-1.6.1.2-r3",
  feature_flags: Object.fromEntries(Object.keys(game.featureFlags).map(key => [key, game.getFeatureFlag(key)])),
  resources: names(game.resPool.resources), buildings: names(game.bld.buildingsData),
  building_stages: game.bld.buildingsData.filter(item => item.stages).map(item => ({ building: item.name, stages: item.stages.map((stage, index) => ({ index, label_key: stage.label })) })),
  jobs: names(game.village.jobs), technologies: names(game.science.techs), policies: names(game.science.policies),
  upgrades: names(game.workshop.upgrades), crafts: names(game.workshop.crafts), races: names(game.diplomacy.races),
  zebra_upgrades: names(game.workshop.zebraUpgrades),
  religion: names(game.religion.religionUpgrades), ziggurat: names(game.religion.zigguratUpgrades),
  cryptotheology: names(game.religion.transcendenceUpgrades), pacts: names(game.religion.pactsManager.pacts),
  perks: names(game.prestige.perks), challenges: names(game.challenges.challenges),
  missions: names(game.space.programs), planets: names(game.space.planets),
  space_buildings: game.space.planets.map(planet => ({ planet: planet.name, buildings: names(planet.buildings) })),
  chronoforge: names(game.time.chronoforgeUpgrades), void_space: names(game.time.voidspaceUpgrades),
  achievements: names(game.achievements.achievements),
  badges: names(game.achievements.badges), biomes: names(game.village.map.biomes),
};
for (const [relative, value] of [
  ["crates/kitten-core/tests/fixtures/alpha-r3.json", { baseline: "alpha-1.6.1.2-r3", scenarios }],
  ["docs/content-inventory.json", inventory],
]) {
  const destination = path.join(root, relative);
  const data = JSON.stringify(value, null, 2) + "\n";
  if (process.argv.includes("--check")) assert.equal(fs.readFileSync(destination, "utf8"), data, relative);
  else {
    fs.mkdirSync(path.dirname(destination), { recursive: true });
    fs.writeFileSync(destination, data);
  }
}
console.log(`${scenarios.length} alpha scenarios and content inventory ${process.argv.includes("--check") ? "verified" : "generated"}.`);
