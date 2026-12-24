// Serves the lab below /theme as a path-prefix proxy does: it strips the prefix, keeps the
// Host header, and sends the prefix in X-Forwarded-Prefix.
import { request, createServer } from 'node:http'

const PREFIX = '/theme'
const upstream = Number(process.env.LAB_PORT ?? '18341')
const port = Number(process.env.PROXY_PORT ?? '18342')

createServer((incoming, outgoing) => {
    const url = incoming.url ?? '/'
    if (!url.startsWith(`${PREFIX}/`)) {
        outgoing.writeHead(404).end()
        return
    }
    const forwarded = request(
        { host: '127.0.0.1', port: upstream, method: incoming.method, path: url.slice(PREFIX.length), headers: { ...incoming.headers, 'x-forwarded-prefix': PREFIX } },
        (response) => {
            outgoing.writeHead(response.statusCode ?? 502, response.headers)
            response.pipe(outgoing)
        },
    )
    forwarded.on('error', () => outgoing.writeHead(502).end())
    incoming.pipe(forwarded)
}).listen(port, '127.0.0.1')
