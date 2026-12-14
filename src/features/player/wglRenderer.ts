import type { WglFramePacket } from '../../ipc/tauriBridge';

export interface WglCanvasBlitter {
    draw: (packet: WglFramePacket) => void;
    dispose: () => void;
}

const VERT_SRC = `#version 300 es
in vec2 a_pos;
out vec2 v_uv;
void main() {
    v_uv = vec2((a_pos.x + 1.0) * 0.5, 1.0 - (a_pos.y + 1.0) * 0.5);
    gl_Position = vec4(a_pos, 0.0, 1.0);
}`;

const FRAG_SRC = `#version 300 es
precision mediump float;
uniform sampler2D u_tex;
in vec2 v_uv;
out vec4 outColor;
void main() {
    vec4 bgra = texture(u_tex, v_uv);
    outColor = vec4(bgra.b, bgra.g, bgra.r, 1.0);
}`;

export function svframeUrl(
    sessionId: string,
    generation: number,
    seq: number
): string {
    return `http://svframe.localhost/session/${encodeURIComponent(sessionId)}/${generation}/${seq}`;
}

export function createWglCanvasBlitter(
    canvas: HTMLCanvasElement
): WglCanvasBlitter {
    let gl: WebGL2RenderingContext | null = null;
    try {
        gl = canvas.getContext('webgl2', { alpha: false, antialias: false });
    } catch {
        gl = null;
    }

    if (gl) {
        const vs = gl.createShader(gl.VERTEX_SHADER);
        const fs = gl.createShader(gl.FRAGMENT_SHADER);
        const prog = gl.createProgram();
        const tex = gl.createTexture();
        const buf = gl.createBuffer();

        if (vs && fs && prog && tex && buf) {
            gl.shaderSource(vs, VERT_SRC);
            gl.compileShader(vs);
            gl.shaderSource(fs, FRAG_SRC);
            gl.compileShader(fs);
            gl.attachShader(prog, vs);
            gl.attachShader(prog, fs);
            gl.linkProgram(prog);

            const linked = gl.getProgramParameter(prog, gl.LINK_STATUS);
            if (linked) {
                gl.useProgram(prog);
                gl.bindBuffer(gl.ARRAY_BUFFER, buf);
                gl.bufferData(
                    gl.ARRAY_BUFFER,
                    new Float32Array([-1, -1, 1, -1, -1, 1, 1, 1]),
                    gl.STATIC_DRAW
                );
                const loc = gl.getAttribLocation(prog, 'a_pos');
                gl.enableVertexAttribArray(loc);
                gl.vertexAttribPointer(loc, 2, gl.FLOAT, false, 0, 0);

                gl.bindTexture(gl.TEXTURE_2D, tex);
                gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
                gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
                gl.texParameteri(
                    gl.TEXTURE_2D,
                    gl.TEXTURE_WRAP_S,
                    gl.CLAMP_TO_EDGE
                );
                gl.texParameteri(
                    gl.TEXTURE_2D,
                    gl.TEXTURE_WRAP_T,
                    gl.CLAMP_TO_EDGE
                );

                return {
                    draw: (packet) => {
                        if (!gl || packet.width <= 0 || packet.height <= 0) return;
                        if (
                            canvas.width !== packet.width ||
                            canvas.height !== packet.height
                        ) {
                            canvas.width = packet.width;
                            canvas.height = packet.height;
                        }
                        gl.viewport(0, 0, packet.width, packet.height);
                        gl.bindTexture(gl.TEXTURE_2D, tex);
                        gl.texImage2D(
                            gl.TEXTURE_2D,
                            0,
                            gl.RGBA,
                            packet.width,
                            packet.height,
                            0,
                            gl.RGBA,
                            gl.UNSIGNED_BYTE,
                            packet.bgra
                        );
                        gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
                    },
                    dispose: () => {
                        gl?.deleteTexture(tex);
                        gl?.deleteBuffer(buf);
                        gl?.deleteProgram(prog);
                        gl?.deleteShader(vs);
                        gl?.deleteShader(fs);
                    },
                };
            }
        }
    }

    let ctx2d: CanvasRenderingContext2D | null = null;
    try {
        ctx2d = canvas.getContext('2d');
    } catch {
        ctx2d = null;
    }

    let imageData: ImageData | null = null;

    return {
        draw: (packet) => {
            if (!ctx2d || packet.width <= 0 || packet.height <= 0) return;
            if (
                canvas.width !== packet.width ||
                canvas.height !== packet.height
            ) {
                canvas.width = packet.width;
                canvas.height = packet.height;
                imageData = null;
            }
            if (
                !imageData ||
                imageData.width !== packet.width ||
                imageData.height !== packet.height
            ) {
                imageData = ctx2d.createImageData(packet.width, packet.height);
            }
            const dst = imageData.data;
            const src = packet.bgra;
            const len = Math.min(dst.length, src.length);
            for (let i = 0; i + 3 < len; i += 4) {
                dst[i] = src[i + 2];
                dst[i + 1] = src[i + 1];
                dst[i + 2] = src[i];
                dst[i + 3] = 255;
            }
            ctx2d.putImageData(imageData, 0, 0);
        },
        dispose: () => {
            imageData = null;
        },
    };
}
