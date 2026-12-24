// Project archives and personal notes use the same services as the CLI.
const researchLibrary = (() => {
  const dialog = document.getElementById('research-library');
  const content = document.getElementById('lib-content');
  const message = document.getElementById('lib-message');
  let revision = 0;
  const queries = {archives: '', memory: ''};
  const outcomes = {complete:{{web-js-experiment-complete}}, incomplete:{{web-js-experiment-incomplete}}, failed:{{web-js-experiment-failed}}, stopped:{{web-js-stopped}},
    interrupted:{{web-js-experiment-interrupted}}, unverified:{{web-js-archive-unverified}}};

  function el(tag, value = '', cls = '') {
    const n = document.createElement(tag);
    n.textContent = value;
    n.className = cls;
    return n;
  }
  function notify(text, error = false) {
    message.className = text ? 'callout ' + (error ? 'err' : 'ok') : '';
    message.textContent = text;
  }
  async function attempt(action, control) {
    const before = revision;
    if (control) control.disabled = true;
    try { await action(); }
    catch (e) { if (dialog.open && before === revision) notify(e.message, true); }
    finally { if (control) control.disabled = false; }
  }
  function button(label, action, primary = false) {
    const b = el('button', label, primary ? 'btn btn-primary' : 'btn');
    b.type = 'button';
    b.onclick = () => attempt(action, b);
    return b;
  }
  function begin(scope) {
    if (!dialog.open) dialog.showModal();
    for (const [id, mode] of [['lib-project','archives'],['lib-personal','memory']]) {
      const b = document.getElementById(id);
      b.setAttribute('aria-pressed', String(scope === mode));
      b.classList.toggle('btn-primary', scope === mode);
    }
    content.replaceChildren();
    notify('');
    return ++revision;
  }
  dialog.addEventListener('close', () => { ++revision; content.replaceChildren(); notify(''); });
  const live = rev => revision === rev && dialog.open;
  async function read(endpoint, params) {
    const response = await fetch('/api/research/' + endpoint + '?' + new URLSearchParams(params));
    if (!response.ok) throw new Error(localText({{web-js-en-archive-http-error}}, response.status));
    const body = await response.json();
    if (!body.ok) throw new Error(body.message);
    return body;
  }
  async function send(endpoint, data) {
    const body = await postJSON('/api/research/' + endpoint, data);
    if (!body.ok) throw new Error(body.message);
    return body;
  }
  function meta(tags) { return tags.map(t => '#' + t).join(' '); }
  function field(form, label, kind, value, required = false) {
    const wrap = el('label', label, 'field');
    const input = el(kind);
    input.value = value || '';
    input.required = required;
    wrap.append(input);
    form.append(wrap);
    return input;
  }
  function submit(form, label, action) {
    const b = el('button', label, 'btn btn-primary');
    b.type = 'submit';
    form.append(b);
    form.onsubmit = event => { event.preventDefault(); if (!b.disabled) attempt(action, b); };
  }
  const splitTags = input => input.value.split(/[,，]/u).map(t => t.trim()).filter(Boolean);

  async function open(scope = 'archives') {
    const rev = begin(scope);
    const personal = scope === 'memory';
    const search = el('form', '', 'lib-bar');
    const input = el('input');
    input.type = 'search';
    input.placeholder = personal ? {{web-js-notes-search}} : {{web-js-archive-search}};
    input.setAttribute('aria-label', input.placeholder);
    input.value = queries[scope];
    search.append(input);
    submit(search, {{web-js-library-search}}, () => { queries[scope] = input.value.trim(); return open(scope); });
    if (personal) search.append(button({{web-js-note-add}}, () => noteForm()));
    content.append(search);
    try {
      const {items} = await read(scope, {q: queries[scope]});
      if (!live(rev)) return;
      if (!items.length) content.append(el('p', queries[scope] ? {{web-js-library-no-matches}} :
        personal ? {{web-js-notes-empty}} : {{web-js-archives-empty}}, 'rs-sub'));
      for (const item of items) {
        const row = el('article', '', 'lib-entry');
        row.append(el('strong', personal ? item.title : item.topic + ' · ' + item.run));
        const text = personal ? item.text : item.lesson;
        row.append(el('p', text));
        const source = personal && item.source ? localText({{web-js-note-source}}, item.source.project, item.source.slug, item.source.run, outcomes[item.source.outcome] || item.source.outcome) : '';
        row.append(el('div', [personal ? source : outcomes[item.outcome], meta(item.tags)].filter(Boolean).join(' · '), 'rs-sub'));
        const actions = el('div', '', 'lib-bar');
        if (personal) {
          if (rs.state && !rs.creating && !rs.state.running && rsFlow(rs.state).reachable.ideas) {
            actions.append(button({{web-js-note-use-feedback}}, () => {
              const ref = item.source ? localText({{web-js-note-run-ref}}, item.source.slug, item.source.run) : '';
              const selected = localText({{web-js-note-feedback-quote}}, item.title, ref) + '\n' + item.text;
              rs.fb.ideas = [rs.fb.ideas, selected].filter(Boolean).join('\n\n');
              dialog.close();
              goStep('ideas');
              const box = document.getElementById('rs-redo-ideas');
              if (box) box.hidden = false;
              document.getElementById('rs-fb-ideas')?.focus();
            }));
          }
          actions.append(button({{web-js-edit-note}}, () => noteForm(item)), button({{web-js-copy-note}}, async () => {
            await navigator.clipboard.writeText(item.text); if (live(rev)) notify({{web-js-copied-note}});
          }), button({{web-js-delete-note}}, async () => {
            if (!window.confirm(localText({{web-js-note-delete-confirm}}, item.title))) return;
            await send('memory', {action:'remove', id:item.id});
            if (live(rev)) await open('memory');
          }));
        } else {
          actions.append(button({{web-js-archive-view}}, () => detail(item.slug, item.run)));
        }
        row.append(actions);
        content.append(row);
      }
    } catch (e) { if (live(rev)) notify(e.message, true); }
  }

  function noteForm(note) {
    const rev = begin('memory');
    const form = el('form', '', 'field');
    content.append(el('h3', note ? {{web-js-note-edit-title}} : {{web-js-note-new-title}}), form);
    const title = field(form, {{web-js-note-title}}, 'input', note?.title, true);
    const text = field(form, {{web-js-note-text}}, 'textarea', note?.text, true);
    const tags = field(form, {{web-js-library-tags}}, 'input', note?.tags.join(', '));
    submit(form, {{web-js-save-note}}, async () => {
      await send('memory', {action:note ? 'edit' : 'add', id:note?.id, title:title.value, text:text.value, tags:splitTags(tags)});
      if (live(rev)) { queries.memory = ''; await open('memory'); }
    });
    title.focus();
  }

  async function capture(run) {
    const slug = rs.slug;
    const rev = begin('archives');
    try {
      // On a second visit, open the original snapshot instead of offering an edit that cannot apply.
      const {items} = await read('archives', {topic:slug, q:run});
      if (!live(rev)) return;
      if (items.some(a => a.run === run)) return detail(slug, run);
      const form = el('form', '', 'field');
      content.append(el('h3', localText({{web-js-archive-run-title}}, run)), form);
      const experiment = rs.state?.artifacts.experiments.find(e => e.id === run);
      const excerpt = Array.from(experiment?.report?.trim() || '').slice(0, 600).join('');
      const lesson = field(form, {{web-js-archive-lesson}}, 'textarea', experiment?.memory || excerpt);
      lesson.placeholder = {{web-js-archive-lesson-prompt}};
      const tags = field(form, {{web-js-library-tags}}, 'input', '');
      form.append(el('p', {{web-js-archive-explain}}, 'rs-sub'));
      submit(form, {{web-js-archive-save}}, async () => {
        await send('archive', {slug, run, lesson:lesson.value, tags:splitTags(tags)});
        if (live(rev)) await detail(slug, run);
      });
      lesson.focus();
    } catch (e) { if (live(rev)) notify(e.message, true); }
  }

  async function detail(slug, run) {
    const rev = begin('archives');
    try {
      const {archive:a, report} = await read('archive', {slug, run});
      if (!live(rev)) return;
      const row = el('article', '', 'lib-entry');
      content.append(row);
      row.append(el('h3', a.topic + ' · ' + a.run), el('div', (outcomes[a.outcome] || a.outcome) + ' · ' + a.archived_at + ' ' + meta(a.tags), 'rs-sub'),
        el('p', a.lesson || {{web-js-archive-no-lesson}}));
      if (a.missing.length) row.append(el('p', localText({{web-js-archive-missing-evidence}}, a.missing.join(', '))));
      if (report) {
        const section = el('details');
        section.append(el('summary', {{web-js-archive-view-report}}), el('pre', report));
        row.append(section);
      }
      const files = el('details');
      files.append(el('summary', localText({{web-js-archive-files-count}}, a.file_count)), el('p', 'research/' + slug + '/archives/' + run + '/files/'));
      for (const [path, file] of Object.entries(a.files)) files.append(el('div', path + ' · ' + file.bytes + ' B', 'rs-sub'));
      row.append(files);
      const actions = el('div', '', 'lib-bar');
      actions.append(button({{web-js-archive-verify-files}}, async () => {
        const r = await send('archive/verify', {slug, run});
        if (live(rev)) notify(localText({{web-js-archive-files-verified}}, r.verified_files));
      }));
      if (a.lesson) actions.append(button({{web-js-archive-save-to-notes}}, async () => {
        await send('memory', {action:'promote', slug, run});
        if (live(rev)) { queries.memory = ''; await open('memory'); }
      }, true));
      row.append(actions);
    } catch (e) { if (live(rev)) notify(e.message, true); }
  }

  return {open, capture};
})();
