// Types for the Slash Socket client. Pass your socket's generated field types
// (GET /types.d.ts on your server) to get typed fields:
//
//   import type { Fields } from "./socket-fields"
//   const socket = connect<Fields>("wss://live.example.com")
//   socket.field("chat").push({ text: "hi" })   // checked against the shape

export type FieldType = "value" | "counter" | "list" | "map" | "stream" | "presence"
export type Access = "anyone" | "signed-in" | "owner"

/** Who did something, as everyone sees it. */
export interface Author {
  /** The connection id ("owner" for the owner). */
  id: string
  /** Stable across reconnects: "user:<sub>", "anon:<id>" or "conn:<id>". */
  visitor: string
  name: string
  color: string
  avatar?: string
  signedIn: boolean
}

export interface Item<V> {
  id: string
  /** Unix milliseconds. */
  at: number
  by: Author
  value: V
}

export interface Entry<V> {
  at: number
  by: Author
  value: V
}

export interface Member<V> extends Author {
  state: V | null
}

export interface StreamFrame<V> {
  from: Author
  value: V
  /** When it arrived, Unix milliseconds. */
  at: number
}

/** One field's description in a manifest's generated types. */
export interface FieldSpec {
  type: FieldType
  value: unknown
}

export type FieldsMap = Record<string, FieldSpec>

/** The state each field type holds. */
export type StateOf<F extends FieldSpec> = F["type"] extends "value"
  ? F["value"] | null
  : F["type"] extends "counter"
    ? number
    : F["type"] extends "list"
      ? Item<F["value"]>[]
      : F["type"] extends "map"
        ? Record<string, Entry<F["value"]>>
        : F["type"] extends "stream"
          ? Record<string, StreamFrame<F["value"]>>
          : F["type"] extends "presence"
            ? Member<F["value"]>[]
            : unknown

export interface FieldEvent {
  op: string
  [key: string]: unknown
}

export declare class SocketError extends Error {
  code: string
}

export declare class Field<F extends FieldSpec = FieldSpec> {
  readonly name: string
  readonly type: F["type"] | null
  readonly read: Access | null
  readonly write: Access | null
  readonly keep: number | null
  /** undefined until the welcome. */
  readonly state: StateOf<F> | undefined
  subscribe(fn: (state: StateOf<F>, event: FieldEvent) => void): () => void
  /** For React: useSyncExternalStore(field.listen, field.get) */
  listen: (onChange: () => void) => () => void
  get: () => StateOf<F> | undefined

  /** value: replace · presence: set your own state */
  set(value: F["value"]): Promise<void>
  /** counter */
  incr(by?: number): Promise<void>
  decr(by?: number): Promise<void>
  /** list */
  push(value: F["value"]): Promise<void>
  /** map: your own entry */
  put(value: F["value"]): Promise<void>
  drop(): Promise<void>
  mine(): Entry<F["value"]> | null
  /** stream: at most once per animation frame, never acknowledged */
  send(value: F["value"]): void
}

export interface ConnectOptions {
  name?: string
  avatar?: string
  /** #rgb or #rrggbb */
  color?: string
  /** A visitor token from your backend (HS256, signed with SOCKET_TOKEN_SECRET), or a function that fetches one. */
  token?: string | (() => string | Promise<string>)
  /** Your own stable visitor id, or false for none. Defaults to one kept in localStorage. */
  visitor?: string | false
  /** Reconnect after drops (true). */
  reconnect?: boolean
}

export interface ServerInfo {
  name: string
  title: string | null
  version: string
}

export declare class Socket<Fields extends FieldsMap = FieldsMap> {
  readonly url: string
  readonly status: "connecting" | "open" | "closed"
  readonly id: string | null
  readonly me: Author | null
  readonly server: ServerInfo | null
  readonly error: SocketError | null
  /** Resolves with the socket after the first welcome. */
  readonly ready: Promise<Socket<Fields>>
  field<K extends keyof Fields & string>(name: K): Field<Fields[K]>
  on(event: "status", fn: (status: Socket["status"]) => void): () => void
  on(event: "welcome", fn: (welcome: unknown) => void): () => void
  on(event: "error", fn: (error: SocketError) => void): () => void
  on(event: "message", fn: (message: FieldEvent) => void): () => void
  identify(identity: Pick<ConnectOptions, "name" | "avatar" | "color" | "token">): void
  close(): void
}

export declare function connect<Fields extends FieldsMap = FieldsMap>(
  url: string,
  options?: ConnectOptions
): Socket<Fields>

export default connect
