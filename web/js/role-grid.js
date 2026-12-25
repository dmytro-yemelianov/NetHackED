// The developer page's creator: a button per role of the engine's list.

// The race a button takes where C allows the role several; else human, else the first.
const PREFERRED = { barbarian: 'orc', healer: 'gnome' };

const title = (word) => word[0].toUpperCase() + word.slice(1);

export function roleButtons({ roles }, isUk) {
  return roles.map((r) => {
    const role = r.id.toLowerCase();
    const race = [PREFERRED[role], 'human']
      .map((id) => r.races.find((x) => x.id.toLowerCase() === id))
      .find(Boolean) ?? r.races[0];
    const label = isUk ? `${r.name_uk} (${title(race.name_uk)})` : `${r.title} (${title(race.name)})`;
    return { role, race: race.id.toLowerCase(), label };
  });
}

// Fills `grid`, `chosen` active; a click calls `pick(role, race)`.
export function showRoles(grid, buttons, chosen, pick) {
  grid.replaceChildren(...buttons.map(({ role, race, label }) => {
    const b = document.createElement('button');
    b.className = role === chosen ? 'role-btn active' : 'role-btn';
    b.textContent = label;
    b.addEventListener('click', () => {
      for (const other of grid.querySelectorAll('.role-btn')) other.classList.toggle('active', other === b);
      pick(role, race);
    });
    return b;
  }));
}
