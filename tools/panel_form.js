// Reads the drawn screens (shared/panels) as a Bedrock player gets them: a form with a button for
// every place, and letters before the words that only the pack's files need
// (tools/gen_panel_screen.py says which).
//
//   const page = require('./panel_form').read(form)
//   page.kind, page.look, page.title, page.text
//   page.buttons     // for each button null, or { name, value, path, tone, bar }

const bare = t => t.replace(/§./g, '')
const HEAD = /^(.{64})(none|[rgby]\d\d_)([a-z_]{8})\/([a-z_]{8})/

function button (text) {
  if (!text) return null
  const head = HEAD.exec(text)
  const [name, value] = bare(head ? text.slice(head[0].length) : text).split('\n')
  if (!head) return { name, value: value || '', path: '', tone: '', bar: '' }
  const path = [1, 2, 4, 8, 16, 32, 64].reduce((p, n, i) => p.replace('ABCDEFG'[i].repeat(n), ''), head[1]).replace('Z', '')
  return { name, value: value || '', path, tone: head[4].replace(/_+$/, ''), bar: head[2] === 'none' ? '' : head[2] }
}

function read (form) {
  const head = /^flint:([a-z_]{6}):([a-z_]{8})/.exec((form && form.title) || '')
  const title = bare(head ? form.title.slice(head[0].length) : (form && form.title) || '').trim()
  return {
    kind: head ? head[1].replace(/_+$/, '') : '',
    look: head ? head[2].replace(/_+$/, '') : '',
    title,
    text: bare(String((form && form.content) || '')),
    buttons: ((form && form.buttons) || []).map(b => button(b.text))
  }
}

module.exports = { read, bare }
