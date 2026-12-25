const fs = require("node:fs");
const path = require("node:path");
const vm = require("node:vm");
const assert = require("node:assert/strict");
const { createHash } = require("node:crypto");
const declare = require("../reference/harness/declare.cjs");

const root = path.resolve(__dirname, "..");
const english = JSON.parse(fs.readFileSync(path.join(root, "reference/alpha-r3/res/i18n/en.json")));
const manifest = JSON.parse(fs.readFileSync(path.join(root, "docs/alpha-baseline.json")));
for (const item of [...manifest.loaded_scripts, ...manifest.supporting_observations, ...manifest.auxiliary_files]) {
  if (!item.local_path) continue;
  const data = fs.readFileSync(path.join(root, item.local_path));
  assert.equal(createHash("sha256").update(data).digest("hex"), item.sha256, item.local_path);
}

const kittenIdentities=new WeakMap();
const unlockedTabs=new WeakMap();
const tabOrder=['village','science','workshop','time','queue','stats','space','challenges'];
function tabUnlocks(game) { return tabOrder.filter(id=>unlockedTabs.get(game)?.has(id)); }
function kittenId(game,kitten) {
  const state=kittenIdentities.get(game);
  if(!state.ids.has(kitten))state.ids.set(kitten,state.next++);
  return state.ids.get(kitten);
}
function nextKittenId(game) {
  for(const kitten of [...game.village.sim.kittens,...(game.challenges.reserves.reserveKittens||[])])kittenId(game,kitten);
  return kittenIdentities.get(game).next;
}
function reference() {
  const sandbox = {
    console: { log() {}, trace() {}, warn() {}, error: console.error },
    document: { all: false, title: "Kittens Game" },
    location: { hostname: "kittensgame.com", href: "https://kittensgame.com/alpha/", protocol: "https:" },
    localStorage: {},
    setTimeout: () => 0, clearTimeout() {}, setInterval: () => 0, clearInterval() {},
    React: { createElement() {} },
    $I: key => typeof key === 'string' && (/^village\.(?:job|trait)\.[A-Za-z]+$/.test(key)
      || key.startsWith("village.loadout.default.") || key === "village.btn.loadout.empty")
      ? english[key] || key : key,
    i18nLang: { getLanguage: () => "en" },
    com: {}, classes: {}, mixin: {},
    Date: class extends Date {
      constructor(...args) { super(...(args.length ? args : [sandbox.Date.now()])); }
      static now() { return 1798070400000; }
    },
    Math: Object.assign(Object.create(Math), { random: () => 0.5 }),
  };
  sandbox.window = sandbox;
  sandbox.self = sandbox;
  sandbox.LCstorage = sandbox.localStorage;
  function extend(...args) {
    const deep = args[0] === true;
    const target = args[deep ? 1 : 0];
    for (const source of args.slice(deep ? 2 : 1)) {
      for (const [key, value] of Object.entries(source || {})) {
        target[key] = deep && value && typeof value === "object"
          ? extend(true, Array.isArray(value) ? [] : {}, value) : value;
      }
    }
    return target;
  }
  const jquery = new Proxy(function() {}, { get: (_target, name) => name === "extend" ? extend : name === "length" ? 0 : jquery, apply: () => jquery });
  sandbox.$ = jquery;
  sandbox.dojo = {
    ...declare(sandbox),
    version: { minor: 6 },
    destroy() {}, empty() {}, byId: () => ({}), create: () => ({ style: {} }),
    forEach: (array, callback) => array.forEach(callback),
    clone: value => Array.isArray(value) ? value.map(sandbox.dojo.clone) : Object.assign({}, value),
    hitch: (owner, callback) => callback.bind(owner),
    connect() {}, publish() {}, subscribe() {}, mixin: Object.assign,
  };
  const context = vm.createContext(sandbox);
  function load(name) {
    vm.runInContext(fs.readFileSync(path.join(root, "reference/alpha-r3", name), "utf8"), context, { filename: name });
  }
  for (const name of [
    "lib/lz-string.js", "lib/md5.js", "config.js", "core.js",
    ...["resources", "calendar", "buildings", "village", "science", "workshop", "diplomacy", "religion", "achievements", "settings", "ui", "space", "prestige", "time", "stats", "challenges", "void", "math"].map(name => `js/${name}.js`),
    "game.js",
  ]) load(name);
  const game = new sandbox.com.nuclearunicorn.game.ui.GamePage();
  const tabs=new Set();unlockedTabs.set(game,tabs);
  const unlock=game.unlock;
  game.unlock=function(data){for(const id of data?.tabs||[])tabs.add(id);return unlock.apply(this,arguments);};
  const updateVillage=game.village.update;
  game.village.update=function(){const result=updateVillage.apply(this,arguments);if(game.villageTab.visible)tabs.add('village');return result;};
  const loadGame=game.load;
  game.load=function(){tabs.clear();const result=loadGame.apply(this,arguments);if(game.villageTab.visible)tabs.add('village');return result;};
  sandbox.game = sandbox.gamePage = game;
  game.setUI(new sandbox.classes.ui.UISystem());
  game.rand = ratio => Math.floor(ratio * 0.5);
  game.load();
  assert.equal(game.science.getPrices(game.science.get("calendar"))[0].val, 30);
  const identities={next:0,ids:new WeakMap()};
  kittenIdentities.set(game,identities);
  for(const kitten of game.village.sim.kittens)identities.ids.set(kitten,identities.next++);
  const add=game.village.sim.addKitten;
  game.village.sim.addKitten=function(...args) {
    const result=add.apply(this,args);
    identities.ids.set(this.kittens.at(-1),identities.next++);
    return result;
  };
  return { game, sandbox };
}

if (require.main === module) {
  const { game } = reference();
  assert.equal(game.getFeatureFlag("VILLAGE_MAP"), false);
  assert.equal(game.getFeatureFlag("MAUSOLEUM_PACTS"), true);
  assert.equal(game.resPool.get("catnip").value, 0);
  console.log("Alpha reference loaded with hosted feature flags.");
}

module.exports = { reference, root, kittenId, nextKittenId, tabUnlocks };
