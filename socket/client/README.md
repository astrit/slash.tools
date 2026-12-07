# @slash.tools/socket

Connect a page to a [Slash Socket](https://slash.tools/socket) server's fields.
The package has no dependencies and runs in browsers and Node 22+.

```js
import { connect } from "@slash.tools/socket"

const socket = connect("wss://live.example.com", { name: "Ada" })
socket.field("chat").subscribe((items) => render(items))
await socket.field("chat").push({ text: "hi" })
```

Every server also serves this file at `/client.js`. The API is documented at
https://slash.tools/socket/docs/client.
