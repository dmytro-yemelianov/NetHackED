// M7a F1: the questions of magic on the page, by their keys: casting and the
// list of spells, prayer, turning, jumping, engraving (with an item, and added
// to), dipping into a potion, breaking a wand, writing with the marker, and the
// status of a polymorphed hero. Run by flows.*.test.mjs.
import assert from 'node:assert/strict';
import test from 'node:test';

const WORDS = {
  en: {
    cast: 'Choose which spell to cast', direction: 'In what direction?', known: 'Currently known spells',
    columns: ['Level', 'Fail', 'Retention'], pray: 'Are you sure you want to pray?', turn: 'you chant',
    jump: 'Where do you want to jump?', dust: 'write in the dust', again: 'add to the writing',
    addto: 'Do you want to add to the current engraving?', engraved: 'You engrave', rust: 'rusts',
    wand: 'really sure you want to break', on: 'What do you want to write on?', what: 'What type of scroll',
    written: 'scroll of light', monster: 'Become what kind of monster?', form: 'the Jackal', web: 'spin a web',
    bars: 'iron bars here',
  },
  uk: {
    cast: 'Оберіть закляття', direction: 'У якому напрямку?', known: 'Відомі закляття',
    columns: ['Рівень', 'Невд.', "Пам'ять"], pray: 'хочете помолитися?', turn: 'таємну формулу',
    jump: 'Куди ви хочете стрибнути?', dust: 'написати тут у пилу', again: 'дописати до напису',
    addto: 'Дописати до того, що тут уже написано?', engraved: 'Ви різьбите', rust: 'іржавіє',
    wand: 'хочете зламати', on: 'використати під напис', what: 'Який сувій',
    written: 'сувій світла', monster: 'На яку істоту', form: 'Шакал', web: 'сплести павутину',
    bars: 'залізні ґрати',
  },
};

export function runMagicFlows(t, lang) {
  const { state, hero, keys, id, seen, through } = t;
  const words = WORDS[lang];
  const tag = (s) => `${lang}: ${s}`;
  const carried = () => JSON.parse(state.session.get_inventory_json());
  const letterOf = (cls) => carried().filter((r) => r.class === cls).at(-1).letter;
  const said = (text) => assert.ok(seen().includes(text), `${text}, saw: ${seen()}`);
  const asked = (text) => {
    through();
    assert.equal(state.mode, 'prompt', `asks ${text}, saw: ${seen()}`);
    said(text);
  };
  const done = () => {
    through();
    assert.equal(state.mode, 'play', `still asking, saw: ${seen()}`);
    assert.equal(state.session.pendingQuestionJson(), 'null');
  };

  test(tag('Z lists the spells and asks a direction (C spell.c)'), () => {
    hero({}, 'wizard');
    keys('Z');
    asked(words.cast);
    words.columns.forEach(said);
    keys('a');
    asked(words.direction);
    keys('<Escape>');
    done();
  });

  test(tag('+ shows level, failure and memory of the known spells'), () => {
    hero({}, 'wizard');
    keys('+');
    asked(words.known);
    words.columns.forEach(said);
    keys('<Escape>');
    done();
  });

  test(tag('#pray asks first, #turn chants, #jump asks a square'), () => {
    hero({}, 'knight');
    keys('#pray', '<Enter>');
    asked(words.pray);
    keys('n');
    done();
    keys('#turn', '<Enter>');
    said(words.turn);
    done();
    hero({}, 'knight');
    keys('#jump', '<Enter>');
    asked(words.jump);
    keys('<Escape>');
    done();
  });

  test(tag('E writes in the dust, and asks whether to add to it'), () => {
    hero();
    keys('E', '-');
    asked(words.dust);
    keys('Elbereth', '<Enter>');
    done();
    keys('E', '-');
    asked(words.again);
    keys('x', '<Enter>');
    asked(words.addto);
    keys('y');
    done();
  });

  test(tag('E engraves with a carried thing'), () => {
    hero({ items: [{ name: 'dagger' }] });
    keys('E', letterOf('Weapon'));
    through();
    assert.equal(id(), 'getlin:engrave');
    keys('ab', '<Enter>');
    said(words.engraved);
    done();
  });

  test(tag('#dip dips into a potion'), () => {
    hero({ items: [{ name: 'dagger' }, { name: 'potion of water' }] });
    keys('#dip', '<Enter>');
    through();
    keys(letterOf('Weapon'));
    through();
    assert.equal(id(), 'getobj:dip_into');
    keys(letterOf('Potion'));
    said(words.rust);
    done();
  });

  test(tag('a wand is broken only when she is sure (C do_break_wand)'), () => {
    hero({ items: [{ name: 'wand of light', spe: 3 }] });
    keys('a', letterOf('Wand'));
    asked(words.wand);
    keys('n');
    done();
    assert.ok(carried().some((r) => r.class === 'Wand'));
  });

  test(tag('the marker asks what to write on and what to write'), () => {
    // the scroll she writes is one she knows, so no roll of luck is asked (C write.c dowrite)
    const light = { name: 'scroll of light', type_known: true };
    hero({ items: [{ name: 'magic marker', spe: 90 }, light, { name: 'scroll of blank paper' }] }, 'wizard');
    keys('a', letterOf('Tool'));
    asked(words.on);
    keys(letterOf('Scroll'));
    asked(words.what);
    keys('light', '<Enter>');
    said(words.written);
    done();
  });

  test(tag('the status shows the form and its hit dice'), () => {
    // With control she still is made a new man one time in five (C polyself.c
    // polyself): such a game is passed over.
    let title, numbers;
    for (let skip = 0n; skip < 8n && !title?.includes(words.form); skip++) {
      hero({ intrinsics: [{ prop: 'PolymorphControl' }], items: [{ name: 'potion of polymorph' }] }, 'valkyrie', { skip });
      keys('q', letterOf('Potion'));
      asked(words.monster);
      keys('jackal', '<Enter>');
      through();
      [title, numbers] = JSON.parse(state.session.statusJson(false, false)).lines;
    }
    assert.ok(title.includes(words.form), title);
    assert.match(numbers, lang === 'uk' ? / КЗ:\d/ : / HD:\d/);
  });

  // Takes the form `name` under polymorph control, as above, and stages `ground` for it.
  const become = (name, ground) => {
    for (let skip = 0n; skip < 8n; skip++) {
      hero({ intrinsics: [{ prop: 'PolymorphControl' }], items: [{ name: 'potion of polymorph' }] }, 'valkyrie', { skip });
      keys('q', letterOf('Potion'));
      asked(words.monster);
      keys(name, '<Enter>');
      through();
      if (JSON.parse(state.session.statusJson(false, false)).lines[1].match(/HD:|КЗ:\d/)) {
        if (ground) assert.ok(!JSON.parse(state.session.step('stage', JSON.stringify(ground))).error);
        return;
      }
    }
    assert.fail(`never ${name}`);
  };

  test(tag('#monster of a spider asks one key: hide or spin (C cmd.c domonability)'), () => {
    become('cave spider');
    keys('#monster', '<Enter>');
    asked(words.web);
    said('[hsq]');
    keys('s');
    done();
  });

  test(tag('e asks of the iron bars a xorn stands in (C eat.c floorfood)'), () => {
    become('xorn', { terrain: [{ kind: 'iron_bars' }] });
    keys('e');
    asked(words.bars);
    keys('n');
    through();
  });

  test(tag('the first-person scene shows the monsters a detection finds'), () => {
    hero({ items: [{ name: 'potion of monster detection' }] }, 'wizard');
    keys('q', letterOf('Potion'));
    through();
    assert.equal(state.pending.kind, 'Position');
    const scene = JSON.parse(state.session.sceneJson(false, false));
    assert.ok(scene.creatures.some((c) => JSON.stringify(c.sense).toLowerCase().includes('detected')), JSON.stringify(scene.creatures));
    keys('<Escape>');
  });
}
