const { reference, root } = require("./reference.cjs");
const fs = require("node:fs"), path = require("node:path"), assert = require("node:assert/strict");
const upgrades = ["astrophysicists", "miningDrill", "unobtainiumDrill", "geodesy"];
const scenarios = [];
for (let mask = 0; mask < 1 << upgrades.length; mask++) {
  const { game } = reference();
  const researched = upgrades.filter((_, index) => mask & (1 << index));
  for (const id of researched) game.workshop.get(id).researched = true;
  game.calculateAllEffects();
  scenarios.push({
    upgrades: researched,
    jobs: game.village.jobs.map(job => ({
      job: job.name,
      production: Object.entries(job.modifiers)
        .filter(([id]) => game.resPool.resources.some(resource => resource.name === id))
        .map(([resource, per_tick]) => ({ resource, per_tick })),
    })),
  });
}
const output = path.join(root, "crates/kitten-core/tests/fixtures/jobs-alpha-r3.json");
const data = JSON.stringify(scenarios, null, 2) + "\n";
if (process.argv.includes("--check")) assert.equal(fs.readFileSync(output, "utf8"), data);
else fs.writeFileSync(output, data);
console.log(`${scenarios.length * scenarios[0].jobs.length} job production cases ${process.argv.includes("--check") ? "verified" : "generated"}.`);
