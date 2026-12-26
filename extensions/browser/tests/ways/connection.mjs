// A connection with numbered commands, as both protocols have it.

import { setTimeout as sleep } from "node:timers/promises";

export class Connection {
  #next = 1;
  #waiting = new Map();

  constructor(socket) {
    this.socket = socket;
    socket.addEventListener("message", ({ data }) => {
      const message = JSON.parse(data);
      const waiting = this.#waiting.get(message.id);
      this.#waiting.delete(message.id);
      if (message.error) {
        waiting?.reject(new Error(`${message.error.message ?? message.error}: ${message.message ?? ""}`));
      } else {
        waiting?.resolve(message.result);
      }
    });
  }

  static async open(address) {
    const socket = new WebSocket(address);
    await new Promise((resolve, reject) => {
      socket.addEventListener("open", resolve, { once: true });
      socket.addEventListener("error", () => reject(new Error(`${address} does not answer`)), {
        once: true,
      });
    });
    return new Connection(socket);
  }

  send(method, params = {}, more = {}) {
    const id = this.#next++;
    const answer = new Promise((resolve, reject) => this.#waiting.set(id, { resolve, reject }));
    this.socket.send(JSON.stringify({ id, method, params, ...more }));
    return answer;
  }
}

/** Tries until something works. A browser needs a while to start. */
export async function soon(work, seconds = 30) {
  for (let left = seconds * 5; ; left -= 1) {
    try {
      return await work();
    } catch (error) {
      if (left === 0) {
        throw error;
      }
      await sleep(200);
    }
  }
}
