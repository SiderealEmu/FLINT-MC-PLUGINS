// What a Bedrock client ends up with from Flint's numbered expressions (`latest` in FLINT-MC's
// src/plugin/own_body.rs): it goes on with every expression it was ever told until that ends, and one
// it already has it does not take again.
class Client {
  constructor () { this.has = []; this.known = new Set(); this.vars = {} }

  tell (text) {
    if (this.known.has(text)) return
    this.known.add(text)
    this.has.push(text)
  }

  // One frame, in the given order (the game's own is not known).
  frame (backwards) {
    const order = backwards ? [...this.has].reverse() : [...this.has]
    const ended = new Set(order.filter(text => this.run(text)))
    this.has = this.has.filter(text => !ended.has(text))
  }

  // The few forms Flint writes, nothing more. True when the expression has ended.
  run (text) {
    let m
    for (const part of text.split(';').filter(Boolean)) {
      if ((m = part.match(/^([\w.]+)=math\.max\(\1\?\?0,(\d+)\)$/))) this.vars[m[1]] = Math.max(this.vars[m[1]] ?? 0, +m[2])
      else if ((m = part.match(/^([\w.]+)=([\w.]+)==(\d+)\?([\d.]+):\(\1\?\?0\)$/))) this.vars[m[1]] = this.vars[m[2]] === +m[3] ? +m[4] : this.vars[m[1]] ?? 0
      else if ((m = part.match(/^return ([\w.]+)>(\d+)$/))) return this.vars[m[1]] > +m[2]
      else if ((m = part.match(/^([\w.]+)=([\d.]+)$/))) this.vars[m[1]] = +m[2]
      else throw new Error(`not a form known here: ${part}`)
    }
    return false
  }
}

module.exports = { Client }
