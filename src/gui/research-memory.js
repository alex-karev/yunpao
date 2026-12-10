// Project archives and personal notes use the same services as the CLI.
const researchLibrary = (() => {
  const dialog = document.getElementById('research-library');
  const content = document.getElementById('lib-content');
  const message = document.getElementById('lib-message');
  let revision = 0;
  const queries = {archives: '', memory: ''};
  const outcomes = {complete:'实验完成', incomplete:'实验未完成', failed:'运行失败', stopped:'已停止',
    interrupted:'已中断', unverified:'证据未核实'};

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
    if (!response.ok) throw new Error('读取失败（HTTP ' + response.status + '）');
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
    input.placeholder = personal ? '搜索个人经验或标签' : '搜索课题、实验编号或标签';
    input.setAttribute('aria-label', input.placeholder);
    input.value = queries[scope];
    search.append(input);
    submit(search, '搜索', () => { queries[scope] = input.value.trim(); return open(scope); });
    if (personal) search.append(button('新增记忆', () => noteForm()));
    content.append(search);
    try {
      const {items} = await read(scope, {q: queries[scope]});
      if (!live(rev)) return;
      if (!items.length) content.append(el('p', queries[scope] ? '没有匹配的记录。' :
        personal ? '个人记忆库还没有记录。' : '项目还没有归档。在实验报告或运行记录中选择「归档实验」。', 'rs-sub'));
      for (const item of items) {
        const row = el('article', '', 'lib-entry');
        row.append(el('strong', personal ? item.title : item.topic + ' · ' + item.run));
        const text = personal ? item.text : item.lesson;
        row.append(el('p', text));
        const source = personal && item.source ? '来源 ' + item.source.project + ' / ' + item.source.slug + ' / ' + item.source.run + ' · ' + (outcomes[item.source.outcome] || item.source.outcome) : '';
        row.append(el('div', [personal ? source : outcomes[item.outcome], meta(item.tags)].filter(Boolean).join(' · '), 'rs-sub'));
        const actions = el('div', '', 'lib-bar');
        if (personal) {
          if (rs.state && !rs.creating && !rs.state.running && rsFlow(rs.state).reachable.ideas) {
            actions.append(button('带入本课题的 idea 意见', () => {
              const ref = item.source ? '（实验 ' + item.source.slug + '/' + item.source.run + '）' : '';
              const selected = '参考经验「' + item.title + '」' + ref + '\n' + item.text;
              rs.fb.ideas = [rs.fb.ideas, selected].filter(Boolean).join('\n\n');
              dialog.close();
              goStep('ideas');
              const box = document.getElementById('rs-redo-ideas');
              if (box) box.hidden = false;
              document.getElementById('rs-fb-ideas')?.focus();
            }));
          }
          actions.append(button('编辑', () => noteForm(item)), button('复制经验', async () => {
            await navigator.clipboard.writeText(item.text); if (live(rev)) notify('已复制经验。');
          }), button('删除', async () => {
            if (!window.confirm('从个人库删除「' + item.title + '」？')) return;
            await send('memory', {action:'remove', id:item.id});
            if (live(rev)) await open('memory');
          }));
        } else {
          actions.append(button('查看归档', () => detail(item.slug, item.run)));
        }
        row.append(actions);
        content.append(row);
      }
    } catch (e) { if (live(rev)) notify(e.message, true); }
  }

  function noteForm(note) {
    const rev = begin('memory');
    const form = el('form', '', 'field');
    content.append(el('h3', note ? '编辑个人记忆' : '新增个人记忆'), form);
    const title = field(form, '标题', 'input', note?.title, true);
    const text = field(form, '经验及适用条件', 'textarea', note?.text, true);
    const tags = field(form, '标签（逗号分隔）', 'input', note?.tags.join(', '));
    submit(form, '保存记忆', async () => {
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
      content.append(el('h3', '归档实验 ' + run), form);
      const experiment = rs.state?.artifacts.experiments.find(e => e.id === run);
      const excerpt = Array.from(experiment?.report?.trim() || '').slice(0, 600).join('');
      const lesson = field(form, '实验经验', 'textarea', experiment?.memory || excerpt);
      lesson.placeholder = '可写下发现、证据位置和下一步。留空会采用本轮记忆草稿或报告摘录。';
      const tags = field(form, '标签（逗号分隔）', 'input', '');
      form.append(el('p', '保存本轮实验目录内的文件副本。', 'rs-sub'));
      submit(form, '保存实验归档', async () => {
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
        el('p', a.lesson || '本轮没有经验摘要。'));
      if (a.missing.length) row.append(el('p', '缺少或无法读取的证据：' + a.missing.join('、')));
      if (report) {
        const section = el('details');
        section.append(el('summary', '查看冻结的报告'), el('pre', report));
        row.append(section);
      }
      const files = el('details');
      files.append(el('summary', '归档文件（' + a.file_count + '）'), el('p', 'research/' + slug + '/archives/' + run + '/files/'));
      for (const [path, file] of Object.entries(a.files)) files.append(el('div', path + ' · ' + file.bytes + ' B', 'rs-sub'));
      row.append(files);
      const actions = el('div', '', 'lib-bar');
      actions.append(button('校验文件', async () => {
        const r = await send('archive/verify', {slug, run});
        if (live(rev)) notify('已校验 ' + r.verified_files + ' 个文件。');
      }));
      if (a.lesson) actions.append(button('将经验存入个人库', async () => {
        await send('memory', {action:'promote', slug, run});
        if (live(rev)) { queries.memory = ''; await open('memory'); }
      }, true));
      row.append(actions);
    } catch (e) { if (live(rev)) notify(e.message, true); }
  }

  return {open, capture};
})();
