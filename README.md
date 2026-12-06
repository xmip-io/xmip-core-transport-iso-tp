# xmip-core-transport-iso-tp

ISO-TP transport: ISO 15765-2, the transport protocol over a Controller Area Network (CAN). One Stream is one ISO-TP message of up to 4095 bytes, or more with the 32-bit length escape. A Receive Location reassembles a message from the single, first and consecutive frames on the CAN interface its address names, `can0`, pacing the sender with flow control; a Send Location segments one onto the bus, obeying the flow control the receiver returns. The bus is the can-bus technology's, and the service links this one on Linux alone, where the kernel's SocketCAN gives it an interface. A technology of [xmip-core-transport](https://github.com/xmip-io/xmip-core-transport).

An arrival's origin is `isotp://<bus>/0x<id>`, the identifier this end transmits under, carried as the CAN identifier the identity gates read. `bus_of` reads the bus back out of such an origin for Unified Diagnostic Services (UDS) and On-Board Diagnostics (OBD-II), which ride on this crate and name the bus in their own origins.

## Acknowledgement

Acceptance is at-most-once here. ISO 15765-2 acknowledges no message it
completed: flow control paces the sender before the data, and nothing answers
the last frame, so nobody is left to tell how the receive cycle ended. Each
message arrives whole. UDS, riding on this crate, answers its requests itself.

## Security

- **The wire.** The host's, both sides: the CAN bus the interface is wired to. ISO 15765-2 defines no protection.
- **What it presents.** Nothing. A Location naming a secret is refused as its node starts.
- **Not spoken yet.** Nothing: its standard defines none (open problem 278).

## The declaration

`src/declaration.rs` declares the settings and the scheme `isotp`, which `Configured` reads; the crate builds with its `declaration` feature alone, as the capability's guide says: [The declaration](https://github.com/xmip-io/xmip-core-transport/blob/main/doc/adding-a-transport.md#the-declaration).

| setting | side | default | what it sets |
| --- | --- | --- | --- |
| `id` | both | required | the CAN identifier this end transmits under |
| `block_size` | both | optional | frames between flow controls; zero for all |
| `separation` | both | optional | least gap between consecutive frames, in milliseconds |
| `escape` | both | optional | whether a payload may pass 4095 bytes |
| `timeout` | both | 1 s | the wait on a peer that stops mid-transfer |

The declaration also holds `DEFAULT_TIMEOUT` and ISO 15765-4's physical pair, `TESTER_ID` and `ECU_ID`: UDS and OBD-II take the wait, and UDS the pair, through this crate's `declaration` feature. The can-bus technology is behind the default feature, and `socketcan` turns the default on with it.

## Not built yet

- A Receive Location keeps to no identifier: it takes every frame on its bus, and records its own `id` as the sender's (open problem 311).

## Verification

The included workflow is manual-only and calls the versioned shared workflow at
`xmip-io/.github@v1`.
