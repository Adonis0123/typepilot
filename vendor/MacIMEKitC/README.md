[MacIMEKitC](https://github.com/harukawu/MacIMEKit/tree/77b37a8e8be7eed4f8ccdb5a399fc10490c6d066/Sources/MacIMEKitC), MIT, copyright 2026 Haruka.
Local change to the header and C source: the optional expectedFocusPID check refuses a request before sending it to a different foreground process.
The synchronous sender waits in a dedicated run loop mode to avoid processing unrelated focus events while awaiting a reply.
