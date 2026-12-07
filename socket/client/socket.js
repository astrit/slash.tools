// Slash Socket client — connect a page to a socket's fields.
//
//   import { connect } from "https://live.example.com/client.js"
//   // or: npm i @slash.tools/socket → import { connect } from "@slash.tools/socket"
//
//   const socket = connect("wss://live.example.com", { name: "Ada" })
//   const chat = socket.field("chat")
//   chat.subscribe((items) => render(items))
//   await chat.push({ text: "hi" })
//
// No dependencies; works in browsers and Node 22+ (global WebSocket). Every
// field's state is replaced, never mutated, on each change — so it drops
// straight into React's useSyncExternalStore or any signal library.

const VISITOR_KEY = "slash-socket:visitor"
const PING_MS = 30_000
const DEAD_MS = 75_000
const BACKOFF_MAX_MS = 10_000
/** Closes that mean "don't come back": auth refused, removed, frame too big. */
const FINAL_CLOSES = new Set([4001, 4003, 4009])

function liveUrl(url) {
  const parsed = new URL(url, typeof location === "undefined" ? undefined : location.href)
  if (parsed.protocol === "https:") parsed.protocol = "wss:"
  if (parsed.protocol === "http:") parsed.protocol = "ws:"
  if (!parsed.pathname.replace(/\/+$/, "").endsWith("/live")) {
    parsed.pathname = `${parsed.pathname.replace(/\/+$/, "")}/live`
  }
  return parsed.toString()
}

function randomId() {
  const bytes = new Uint8Array(12)
  globalThis.crypto.getRandomValues(bytes)
  return Array.from(bytes, (b) => b.toString(36).padStart(2, "0")).join("").slice(0, 20)
}

/** A stable anonymous id per browser, so map entries and counter limits survive reloads. */
function visitorId() {
  try {
    let id = globalThis.localStorage?.getItem(VISITOR_KEY)
    if (!id) {
      id = randomId()
      globalThis.localStorage?.setItem(VISITOR_KEY, id)
    }
    return id
  } catch {
    return randomId()
  }
}

const nextFrame =
  typeof requestAnimationFrame === "function" ? requestAnimationFrame : (fn) => setTimeout(fn, 16)

export class SocketError extends Error {
  constructor(code, message) {
    super(message)
    this.name = "SocketError"
    this.code = code
  }
}

/** One field of the socket. Created by `socket.field(name)`. */
export class Field {
  constructor(socket, name) {
    this.socket = socket
    this.name = name
    /** "value" | "counter" | "list" | "map" | "stream" | "presence" — known after the welcome. */
    this.type = null
    this.read = null
    this.write = null
    this.keep = null
    this.state = undefined
    this._listeners = new Set()
    this._pendingSend = undefined
    this._sendQueued = false
  }

  /** Calls `fn(state, event)` on every change, and now if the state is known. Returns an unsubscribe. */
  subscribe(fn) {
    this._listeners.add(fn)
    if (this.state !== undefined) fn(this.state, { op: "snapshot" })
    return () => this._listeners.delete(fn)
  }

  /** For useSyncExternalStore: `useSyncExternalStore(f.listen, f.get)`. */
  listen = (fn) => this.subscribe(() => fn())
  get = () => this.state

  _set(state, event) {
    this.state = state
    for (const fn of this._listeners) {
      try {
        fn(state, event)
      } catch (error) {
        console.error(`[slash-socket] ${this.name} listener failed:`, error)
      }
    }
  }

  _describe(meta) {
    this.type = meta.type
    this.read = meta.read
    this.write = meta.write
    this.keep = meta.keep ?? null
    const empty = { list: [], map: {}, stream: {}, presence: [] }[meta.type]
    this._set("state" in meta ? (meta.state ?? empty ?? null) : (empty ?? null), { op: "welcome" })
  }

  // ── Writes ──

  /** value: replace it. presence: set your own state. */
  set(value) {
    if (this.type === "presence") this.socket._presence = { field: this.name, value }
    return this.socket._write({ op: "set", field: this.name, value })
  }

  /** counter: add `by` (1 by default). */
  incr(by = 1) {
    return this.socket._write({ op: "incr", field: this.name, by })
  }

  decr(by = 1) {
    return this.incr(-by)
  }

  /** list: append an item. */
  push(value) {
    return this.socket._write({ op: "push", field: this.name, value })
  }

  /** map: set your own entry. */
  put(value) {
    return this.socket._write({ op: "put", field: this.name, value })
  }

  /** map: remove your own entry. */
  drop() {
    return this.socket._write({ op: "drop", field: this.name })
  }

  /** map: your own entry, if you've put one. */
  mine() {
    return this.state?.[this.socket.me?.visitor] ?? null
  }

  /**
   * stream: broadcast to everyone else. Calls within one animation frame
   * collapse into the last one, so it's safe to call on every pointermove.
   */
  send(value) {
    this._pendingSend = value
    if (this._sendQueued) return
    this._sendQueued = true
    nextFrame(() => {
      this._sendQueued = false
      this.socket._sendNow({ op: "send", field: this.name, value: this._pendingSend })
    })
  }

  // ── Incoming ──

  _apply(message) {
    const state = this.state
    switch (message.op) {
      case "value":
      case "counter":
        return this._set(message.value, message)
      case "reset":
        return this._set(message.state, message)
      case "push": {
        const items = [...(state ?? []), message.item]
        const keep = this.keep ?? items.length
        return this._set(items.length > keep ? items.slice(items.length - keep) : items, message)
      }
      case "remove":
        return this._set((state ?? []).filter((item) => item.id !== message.id), message)
      case "put":
        return this._set({ ...state, [message.key]: message.entry }, message)
      case "drop": {
        if (!state || !(message.key in state)) return
        const { [message.key]: _gone, ...rest } = state
        return this._set(rest, message)
      }
      case "stream":
        return this._set({ ...state, [message.from.id]: { from: message.from, value: message.value, at: Date.now() } }, message)
      case "join":
        return this._set([...(state ?? []).filter((m) => m.id !== message.member.id), message.member], message)
      case "member":
        return this._set((state ?? []).map((m) => (m.id === message.member.id ? message.member : m)), message)
      case "leave":
        return this._set((state ?? []).filter((m) => m.id !== message.id), message)
    }
  }

  _gone(id) {
    if (this.type === "stream" && this.state && id in this.state) {
      const { [id]: _gone, ...rest } = this.state
      this._set(rest, { op: "gone", id })
    }
  }
}

export class Socket {
  constructor(url, options = {}) {
    this.url = liveUrl(url)
    this.options = { reconnect: true, ...options }
    /** "connecting" | "open" | "closed" */
    this.status = "connecting"
    /** This connection's id, and who the server says you are (after the welcome). */
    this.id = null
    this.me = null
    this.server = null
    /** The last error the server sent, or why it closed. */
    this.error = null
    this._fields = new Map()
    this._listeners = new Map()
    this._pending = new Map()
    this._queue = []
    this._ref = 0
    this._attempt = 0
    this._presence = null
    this._closedByUser = false
    this._ws = null
    this._timers = []
    this._visitor = options.visitor === false ? null : (options.visitor ?? visitorId())
    this.ready = new Promise((resolve) => (this._resolveReady = resolve))
    this._open()
  }

  /** A field by name. Its `type` and state arrive with the welcome. */
  field(name) {
    let field = this._fields.get(name)
    if (!field) this._fields.set(name, (field = new Field(this, name)))
    return field
  }

  /** "status" (status) · "welcome" (welcome) · "error" (SocketError) · "message" (raw). Returns an off. */
  on(event, fn) {
    if (!this._listeners.has(event)) this._listeners.set(event, new Set())
    this._listeners.get(event).add(fn)
    return () => this._listeners.get(event)?.delete(fn)
  }

  _emit(event, payload) {
    for (const fn of this._listeners.get(event) ?? []) fn(payload)
  }

  _status(status) {
    if (this.status === status) return
    this.status = status
    this._emit("status", status)
  }

  /** Changes your name, avatar, colour or token: reconnects with a new hello. */
  identify(identity) {
    Object.assign(this.options, identity)
    this._ws?.close(4000, "identify")
  }

  close() {
    this._closedByUser = true
    this._clearTimers()
    this._ws?.close(1000, "bye")
    this._status("closed")
    for (const { reject } of this._pending.values()) reject(new SocketError("closed", "The socket was closed."))
    this._pending.clear()
  }

  _clearTimers() {
    for (const timer of this._timers) clearInterval(timer)
    this._timers = []
  }

  async _open() {
    if (this._closedByUser) return
    this._status("connecting")
    const token = typeof this.options.token === "function" ? await this.options.token() : this.options.token
    if (this._closedByUser) return

    const ws = new WebSocket(this.url)
    this._ws = ws
    let heard = Date.now()

    ws.onopen = () => {
      ws.send(
        JSON.stringify({
          op: "hello",
          name: this.options.name ?? undefined,
          avatar: this.options.avatar ?? undefined,
          color: this.options.color ?? undefined,
          token: token ?? undefined,
          visitor: this._visitor ?? undefined,
        })
      )
      this._timers.push(
        setInterval(() => {
          if (Date.now() - heard > DEAD_MS) return ws.close(4000, "no answer")
          if (ws.readyState === 1) ws.send('{"op":"ping"}')
        }, PING_MS)
      )
    }

    ws.onmessage = (event) => {
      heard = Date.now()
      let message
      try {
        message = JSON.parse(event.data)
      } catch {
        return
      }
      this._emit("message", message)
      this._receive(message)
    }

    ws.onclose = (event) => {
      if (this._ws !== ws) return
      this._clearTimers()
      this._ws = null
      this.id = null
      for (const { reject } of this._pending.values()) reject(new SocketError("closed", "The connection closed."))
      this._pending.clear()
      if (this._closedByUser) return this._status("closed")
      if (FINAL_CLOSES.has(event.code) || !this.options.reconnect) {
        this.error ??= new SocketError("closed", event.reason || `Closed (${event.code})`)
        this._emit("error", this.error)
        return this._status("closed")
      }
      this._status("connecting")
      const delay = event.code === 4000 ? 0 : Math.min(BACKOFF_MAX_MS, 500 * 2 ** this._attempt) * (0.5 + Math.random() / 2)
      this._attempt += 1
      setTimeout(() => this._open(), delay)
    }
  }

  _receive(message) {
    switch (message.op) {
      case "welcome": {
        this._attempt = 0
        this.error = null
        this.id = message.id
        this.me = message.you
        this.server = message.server
        for (const [name, meta] of Object.entries(message.fields)) this.field(name)._describe(meta)
        this._status("open")
        this._emit("welcome", message)
        this._resolveReady(this)
        if (this._presence) this._sendNow({ op: "set", field: this._presence.field, value: this._presence.value })
        const queue = this._queue
        this._queue = []
        for (const entry of queue) this._sendWithRef(entry)
        return
      }
      case "ack": {
        const pending = this._pending.get(message.ref)
        this._pending.delete(message.ref)
        return pending?.resolve()
      }
      case "error": {
        const error = new SocketError(message.code, message.message)
        const pending = this._pending.get(message.ref)
        this._pending.delete(message.ref)
        if (pending) return pending.reject(error)
        this.error = error
        return this._emit("error", error)
      }
      case "gone":
        for (const field of this._fields.values()) field._gone(message.id)
        return
      case "pong":
        return
      default:
        if (message.field) this._fields.get(message.field)?._apply(message)
    }
  }

  _sendNow(message) {
    if (this._ws?.readyState === 1 && this.status === "open") this._ws.send(JSON.stringify(message))
  }

  _sendWithRef({ message, resolve, reject }) {
    const ref = ++this._ref
    this._pending.set(ref, { resolve, reject })
    this._ws.send(JSON.stringify({ ...message, ref }))
  }

  /** A write that's acknowledged. Waits for the connection when it's down. */
  _write(message) {
    return new Promise((resolve, reject) => {
      const entry = { message, resolve, reject }
      if (this._ws?.readyState === 1 && this.status === "open") this._sendWithRef(entry)
      else if (this._closedByUser) reject(new SocketError("closed", "The socket was closed."))
      else this._queue.push(entry)
    })
  }
}

/**
 * Connects to a Slash Socket server.
 *
 * @param url  "wss://live.example.com" (or https://, or with /live)
 * @param options  { name, avatar, color, token, visitor, reconnect }
 */
export function connect(url, options) {
  return new Socket(url, options)
}

export default connect
