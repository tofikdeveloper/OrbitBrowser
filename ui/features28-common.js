// Orbit 0.27 — shared names for achievements and the privacy grade.
(() => {
  'use strict';
  const t = s => window.OrbitI18n?.t(s) || s;
  const ACH = {
    shield100: ['Pierwsza tarcza', 'Orbit zablokował 100 reklam i trackerów.'],
    shield1k: ['Twierdza', 'Orbit zablokował 1000 reklam i trackerów.'],
    shield10k: ['Niezniszczalny', 'Orbit zablokował 10 000 reklam i trackerów.'],
    tabs100: ['Żongler kart', 'Otwórz 100 kart.'],
    tabs1k: ['Władca kart', 'Otwórz 1000 kart.'],
    explorer: ['Odkrywca', 'Odwiedź 100 różnych stron.'],
    collector: ['Kolekcjoner', 'Zapisz 50 zakładek.'],
    highlight1: ['Pierwsza kreska', 'Zakreśl tekst na dowolnej stronie.'],
    highlight50: ['Mól książkowy', 'Zakreśl 50 fragmentów.'],
    answer1: ['Kalkulator w kieszeni', 'Skopiuj szybką odpowiedź z paska adresu.'],
    answer50: ['Mózg operacji', 'Skopiuj 50 szybkich odpowiedzi.'],
    dj: ['DJ', 'Zmień głośność karty w mikserze.'],
    clean: ['Czysta strona', 'Odwiedź stronę z oceną prywatności A.'],
    pilot: ['Pilot', 'Zdobądź 100 punktów w Orbit Runner.'],
    ace: ['As przestworzy', 'Zdobądź 500 punktów w Orbit Runner.'],
    owl: ['Nocny marek', 'Przeglądaj sieć między północą a 4:00.'],
    streak7: ['Stały bywalec', 'Używaj Orbit przez 7 dni z rzędu.'],
    balance: ['Tydzień w równowadze', 'Spędź w sieci mniej niż 3 godziny dziennie przez 7 dni z rzędu.'],
  };
  const GRADE_COLORS = { A: '#1fb36b', B: '#7cc244', C: '#e7b416', D: '#f08a24', E: '#e5532d', F: '#d32f4f' };
  const REASONS = {
    http: 'Połączenie nie jest szyfrowane',
    trackers: 'Trackery: {n}',
    ads: 'Reklamy: {n}',
    third: 'Inne firmy na stronie: {n}',
    fingerprint: 'Próby rozpoznania urządzenia: {n}',
  };
  const KINDS = { canvas: 'obraz', webgl: 'karta graficzna', audio: 'dźwięk' };
  window.Orbit28 = {
    t,
    ach: id => (ACH[id] || [id, '']).map(t),
    gradeColor: l => GRADE_COLORS[l] || '#8a8f98',
    reason: r => {
      let text = t(REASONS[r.key] || r.key).replace('{n}', r.n);
      if (r.key === 'fingerprint' && r.kinds?.length) text += ' (' + r.kinds.map(k => t(KINDS[k] || k)).join(', ') + ')';
      return text;
    },
    gradeText: l => t({ A: 'Bardzo dobra prywatność', B: 'Dobra prywatność', C: 'Przeciętna prywatność', D: 'Słaba prywatność', E: 'Zła prywatność', F: 'Bardzo zła prywatność' }[l] || ''),
  };
})();
