/* @ohmygame/game-sdk 0.0.1 */

// packages/game-sdk/src/multiplayer-protocol.ts
var DEFAULT_TICK_MS = 50;
var TICK_MS_RANGE = { min: 20, max: 1e3 };
var MULTIPLAYER_MIN_CLIENTS = 2;
var MULTIPLAYER_MAX_CLIENTS = 32;
function isRecord(value) {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

// packages/game-sdk/src/define-game.ts
function isRealtimeGameDefinition(value) {
  return typeof value === "object" && value !== null && typeof value.tick === "function";
}

// packages/game-sdk/src/rules.ts
var TURN_SECONDS = 60;
function tickMsOf(adapter) {
  return adapter.tickMs ?? DEFAULT_TICK_MS;
}
function checkTickMs(tickMs) {
  if (!Number.isInteger(tickMs) || tickMs < TICK_MS_RANGE.min || tickMs > TICK_MS_RANGE.max)
    throw new Error(`tickMs must be a whole number from ${TICK_MS_RANGE.min} to ${TICK_MS_RANGE.max}.`);
}
function nextTurn(state, now = Date.now()) {
  const index = state.players.findIndex(
    (player) => player.playerId === state.currentPlayerId
  );
  state.currentPlayerId = state.players[(index + 1) % state.players.length]?.playerId ?? "";
  state.turnDeadline = now + TURN_SECONDS * 1e3;
}
function finishMatch(state, winners) {
  state.phase = "finished";
  state.winnerPlayerIds = [...winners];
  state.winnerPlayerId = winners.length === 1 ? winners[0] : "";
}
function createRoomAdapter(mode, players = { min: MULTIPLAYER_MIN_CLIENTS, max: MULTIPLAYER_MAX_CLIENTS }, clock = Date.now) {
  return {
    mode,
    players,
    initialState: () => ({
      phase: "lobby",
      ownerId: "",
      currentPlayerId: "",
      winnerPlayerId: "",
      turnDeadline: 0,
      players: []
    }),
    validateCommand(state, playerId, command) {
      if (state.phase === "closed") throw new Error("The room is closed.");
      if (command.type === "close" || command.type === "kick") {
        if (state.ownerId !== playerId)
          throw new Error("Only the room owner can manage this room.");
        if (command.type === "kick" && (!state.players.some(
          (p) => p.playerId === command.payload?.playerId
        ) || command.payload?.playerId === playerId))
          throw new Error("Choose another player to remove.");
      } else if (command.type === "start" || command.type === "restart") {
        if (state.ownerId !== playerId)
          throw new Error("Only the room owner can start the match.");
        if (command.type === "start" && state.phase !== "lobby")
          throw new Error("The match has already started.");
        if (command.type === "restart" && state.phase !== "finished")
          throw new Error("Finish this match before starting another.");
      } else throw new Error("This game does not support that action.");
    },
    applyCommand(state, _playerId, command) {
      const next = structuredClone(state);
      if (command.type === "close") next.phase = "closed";
      else if (command.type === "kick") {
        const id = command.payload.playerId;
        if (next.currentPlayerId === id) nextTurn(next);
        next.players = next.players.filter((p) => p.playerId !== id);
        if (next.phase === "playing" && next.players.length < players.min) finishMatch(next, []);
      } else if (command.type === "start" || command.type === "restart") {
        next.phase = "playing";
        next.winnerPlayerId = "";
        delete next.winnerPlayerIds;
        next.currentPlayerId = next.players[0].playerId;
        next.turnDeadline = clock() + TURN_SECONDS * 1e3;
      }
      return next;
    }
  };
}
var ROOM_COMMANDS = /* @__PURE__ */ new Set(["start", "restart", "close", "kick"]);
function random() {
  return globalThis.crypto.getRandomValues(new Uint32Array(1))[0] / 2 ** 32;
}
function seededRandom(state) {
  let t = state.seed + 1831565813 >>> 0;
  state.seed = t;
  t = Math.imul(t ^ t >>> 15, t | 1);
  t ^= t + Math.imul(t ^ t >>> 7, t | 61);
  return ((t ^ t >>> 14) >>> 0) / 2 ** 32;
}
function seatAfter(state, playerId) {
  const index = state.players.findIndex((player) => player.playerId === playerId);
  return state.players[(index + 1) % state.players.length]?.playerId ?? "";
}
function context(state, now) {
  const draw = typeof state.seed === "number" ? () => seededRandom(state) : random;
  return {
    players: state.players.map((player) => player.playerId),
    ownerId: state.ownerId,
    currentPlayer: state.currentPlayerId,
    random: draw,
    shuffle(items) {
      const copy = [...items];
      for (let index = copy.length - 1; index > 0; index--) {
        const other = Math.floor(draw() * (index + 1));
        [copy[index], copy[other]] = [copy[other], copy[index]];
      }
      return copy;
    },
    now: () => now
  };
}
function plainGame(value, source) {
  if (!isRecord(value)) throw new Error(`${source} must return an object.`);
  try {
    return JSON.parse(JSON.stringify(value));
  } catch {
    throw new Error(`${source} must return plain data.`);
  }
}
function checkPlayers({ min, max }) {
  if (!Number.isInteger(min) || !Number.isInteger(max) || min < 1 || max < min || max > MULTIPLAYER_MAX_CLIENTS)
    throw new Error(`players must be whole numbers from 1 to ${MULTIPLAYER_MAX_CLIENTS}, with min no more than max.`);
}
function compileGame(definition, { clock = Date.now } = {}) {
  return isRealtimeGameDefinition(definition) ? compileRealtimeGame(definition, clock) : compileTurnGame(definition, clock);
}
function compileTurnGame(definition, clock) {
  const moves = definition.moves;
  checkPlayers(definition.players);
  const { min, max } = definition.players;
  const turnMs = (definition.turnSeconds ?? TURN_SECONDS) * 1e3;
  if (!Number.isFinite(turnMs) || turnMs <= 0) throw new Error("turnSeconds must be positive.");
  const room = createRoomAdapter("turn-based", { min, max }, clock);
  const validated = /* @__PURE__ */ new WeakMap();
  function play(state, playerId, command) {
    const { action, ...args } = command.payload ?? {};
    const entry = typeof action === "string" && Object.hasOwn(moves, action) ? moves[action] : void 0;
    if (!entry) throw new Error("This game has no such move.");
    const move = typeof entry === "function" ? { run: entry } : entry;
    const by = move.by ?? "current";
    if (state.phase === "finished" ? !move.afterEnd : state.phase !== "playing")
      throw new Error(state.phase === "finished" ? "The match has ended." : "The match has not started.");
    if (!state.players.some((player) => player.playerId === playerId)) throw new Error("Only seated players can move.");
    if (by === "owner" && playerId !== state.ownerId) throw new Error("Only the room owner can do that.");
    if (by === "current" && playerId !== state.currentPlayerId) throw new Error("It is another player's turn.");
    const now = clock();
    const next = structuredClone(state);
    let chosen;
    const ctx = {
      ...context(next, now),
      playerId,
      setCurrentPlayer(id) {
        if (!next.players.some((player) => player.playerId === id)) throw new Error("setCurrentPlayer needs a seated player.");
        chosen = id;
      }
    };
    const draft = structuredClone(next.game ?? {});
    const returned = move.run(draft, ctx, args);
    next.game = plainGame(returned === void 0 ? draft : returned, `The ${action} move`);
    const result = definition.endIf?.(next.game, context(next, now));
    if (result) finishMatch(next, result.winners);
    else {
      next.phase = "playing";
      next.winnerPlayerId = "";
      delete next.winnerPlayerIds;
      next.currentPlayerId = chosen ?? (by === "current" ? seatAfter(next, playerId) : next.currentPlayerId);
      next.turnDeadline = now + turnMs;
    }
    return next;
  }
  return {
    mode: "turn-based",
    players: { min, max },
    initialState: room.initialState,
    validateCommand(state, playerId, command) {
      if (ROOM_COMMANDS.has(command.type)) return room.validateCommand(state, playerId, command);
      if (command.type !== "action") throw new Error("This game only accepts its moves.");
      validated.set(command, play(state, playerId, command));
    },
    applyCommand(state, playerId, command) {
      if (!ROOM_COMMANDS.has(command.type)) return validated.get(command) ?? play(state, playerId, command);
      const next = room.applyCommand(state, playerId, command);
      const now = clock();
      if (command.type === "kick" && state.phase === "playing") {
        if (next.currentPlayerId !== state.currentPlayerId) next.turnDeadline = now + turnMs;
        const result = definition.endIf?.(next.game, context(next, now));
        if (result) finishMatch(next, result.winners);
      }
      return next;
    },
    // The room calls it after start and restart, with the finished match on a restart.
    onRoundStart(state, now, finished) {
      const next = structuredClone(state);
      const previous = finished?.game === void 0 ? void 0 : structuredClone(finished.game);
      next.game = plainGame(definition.setup(context(next, now), previous), "setup");
      next.turnDeadline = now + turnMs;
      return next;
    },
    onTurnTimeout(state, now) {
      const next = structuredClone(state);
      const late = next.currentPlayerId;
      let chosen;
      if (definition.timeout && next.game !== void 0) {
        const ctx = {
          ...context(next, now),
          playerId: late,
          setCurrentPlayer(id) {
            if (!next.players.some((player) => player.playerId === id)) throw new Error("setCurrentPlayer needs a seated player.");
            chosen = id;
          }
        };
        const draft = structuredClone(next.game);
        const returned = definition.timeout(draft, ctx);
        next.game = plainGame(returned === void 0 ? draft : returned, "timeout");
        const result = definition.endIf?.(next.game, context(next, now));
        if (result) {
          finishMatch(next, result.winners);
          return next;
        }
      }
      next.currentPlayerId = chosen ?? seatAfter(next, late);
      next.turnDeadline = now + turnMs;
      return next;
    },
    viewFor(state, playerId) {
      if (!definition.playerView || state.game === void 0) return state;
      return {
        ...state,
        game: plainGame(definition.playerView(state.game, context(state, clock()), playerId), "playerView")
      };
    }
  };
}
function realtimeContext(state, now) {
  const { players, ownerId, random: random2, shuffle } = context(state, now);
  return {
    players,
    connected: state.players.filter((player) => player.connected).map((player) => player.playerId),
    ownerId,
    random: random2,
    shuffle,
    now: () => now
  };
}
function compileRealtimeGame(definition, clock) {
  checkPlayers(definition.players);
  if (definition.tickMs !== void 0) checkTickMs(definition.tickMs);
  if (typeof definition.input !== "function") throw new Error("Realtime rules need an input function that reads each player's input.");
  const readAction = definition.action;
  if (readAction !== void 0 && typeof readAction !== "function") throw new Error("action must be a function that reads one action.");
  const room = createRoomAdapter("realtime", definition.players, clock);
  const update = (state, now, source, run) => {
    const next = structuredClone(state);
    const ctx = realtimeContext(next, now);
    const draft = structuredClone(next.game ?? {});
    const returned = run(draft, ctx);
    next.game = plainGame(returned === void 0 ? draft : returned, source);
    const result = definition.endIf?.(next.game, ctx);
    if (result) finishMatch(next, result.winners);
    return next;
  };
  const begin = (state, now, finished) => {
    const next = structuredClone(state);
    const previous = finished?.game === void 0 ? void 0 : structuredClone(finished.game);
    next.game = plainGame(definition.setup(realtimeContext(next, now), previous), "setup");
    return next;
  };
  const running = (state) => state.phase === "playing" && state.game !== void 0;
  return {
    ...room,
    tickMs: definition.tickMs,
    playerView: definition.playerView !== void 0,
    validateInput(input, playerId) {
      definition.input(input, playerId);
    },
    ...readAction ? {
      validateAction(action, playerId) {
        readAction(action, playerId);
      }
    } : {},
    step(state, inputs, now, dt, actions) {
      if (!running(state)) return state;
      const read = {};
      for (const [playerId, { input }] of inputs) {
        try {
          read[playerId] = definition.input(input, playerId);
        } catch {
        }
      }
      const acted = [];
      for (const { playerId, action } of readAction ? actions : []) {
        try {
          acted.push({ playerId, action: readAction(action, playerId) });
        } catch {
        }
      }
      return update(state, now, "tick", (G, ctx) => definition.tick(G, ctx, read, dt, acted));
    },
    applyCommand(state, playerId, command) {
      const next = room.applyCommand(state, playerId, command);
      const now = clock();
      const removed = command.type === "kick" ? command.payload?.playerId : void 0;
      if (removed && running(next) && definition.leave)
        return update(next, now, "leave", (G, ctx) => definition.leave(G, ctx, removed));
      return next;
    },
    onRoundStart: (state, now, finished) => begin(state, now, finished),
    onPlayerJoin(state, playerId, now) {
      if (!running(state) || !definition.join) return state;
      return update(state, now, "join", (G, ctx) => definition.join(G, ctx, playerId));
    },
    onPlayerLeave(state, playerId, now) {
      if (!running(state) || !definition.leave) return state;
      return update(state, now, "leave", (G, ctx) => definition.leave(G, ctx, playerId));
    },
    viewFor(state, playerId) {
      if (!definition.playerView || state.game === void 0) return state;
      return {
        ...state,
        game: plainGame(definition.playerView(state.game, realtimeContext(state, clock()), playerId), "playerView")
      };
    }
  };
}

// packages/game-sdk/src/host.ts
var HOST_MESSAGE_MAX_BYTES = 128 * 1024;
function hostViews(adapter, state) {
  const views = {};
  for (const id of [...state.players.map((player) => player.playerId), ""]) {
    const view = adapter.viewFor ? adapter.viewFor(state, id || void 0) : state;
    views[id] = view.game ?? {};
  }
  return views;
}
function runHostRequest(adapter, request, playerView) {
  const { requestId, state, now } = request;
  try {
    let next;
    switch (request.kind) {
      case "command": {
        const { playerId, command } = request;
        if (command.type === "start" || command.type === "restart") {
          const connected = state.players.filter((player) => player.connected).length;
          if (connected < adapter.players.min) {
            const { min, max } = adapter.players;
            throw new Error(`This game needs ${min === max ? `exactly ${min}` : `${min} to ${max}`} connected players to start.`);
          }
        }
        adapter.validateCommand(state, playerId, command);
        next = adapter.applyCommand(state, playerId, command);
        if ((command.type === "start" || command.type === "restart") && adapter.onRoundStart)
          next = adapter.onRoundStart(next, now, command.type === "restart" ? state : void 0);
        break;
      }
      case "join":
        next = adapter.onPlayerJoin ? adapter.onPlayerJoin(state, request.playerId, now) : state;
        break;
      case "leave":
        next = adapter.onPlayerLeave ? adapter.onPlayerLeave(state, request.playerId, now) : state;
        break;
      case "round":
        next = adapter.onRoundStart ? adapter.onRoundStart(state, now, request.finished) : state;
        break;
      case "timeout":
        if (adapter.onTurnTimeout) next = adapter.onTurnTimeout(state, now);
        else {
          next = structuredClone(state);
          nextTurn(next, now);
        }
        break;
    }
    return { requestId, state: next, ...playerView ? { views: hostViews(adapter, next) } : {} };
  } catch (cause) {
    return { requestId, error: cause instanceof Error ? cause.message.slice(0, 300) : "The rules refused the request." };
  }
}

// packages/game-sdk/src/testing.ts
var SIMULATED_ROUND_RESTART_MS = 3e3;
var SimulatedRoom = class {
  adapter;
  realtime;
  tickMs;
  dropIn;
  maxClients;
  seed;
  clock;
  current;
  inputs = /* @__PURE__ */ new Map();
  actions = [];
  commands = 0;
  /** When the last round finished, for a drop-in room's restart. */
  finishedAt;
  /** Time advanced toward the next realtime tick. */
  pending = 0;
  constructor(rules, options) {
    this.clock = options.now ?? 0;
    this.adapter = compileGame(rules, { clock: () => this.clock });
    this.realtime = this.adapter.mode === "realtime";
    this.tickMs = tickMsOf(this.adapter);
    this.dropIn = options.dropIn ?? false;
    this.maxClients = options.maxClients ?? this.adapter.players.max;
    this.seed = options.seed ?? 1;
    if (!Number.isInteger(this.seed)) throw new Error("seed must be a whole number.");
    if (!Number.isInteger(this.maxClients) || this.maxClients < 1 || this.maxClients > this.adapter.players.max)
      throw new Error(`maxClients must be a whole number from 1 to the rules' ${this.adapter.players.max} players.`);
    if (!options.players.length) throw new Error("A room needs at least one player.");
    this.current = this.adapter.initialState();
    for (const playerId of options.players) this.join(playerId);
  }
  /** The game as the rules keep it, unfiltered: G. */
  get game() {
    return this.current.game === void 0 ? void 0 : structuredClone(this.current.game);
  }
  /** The whole room state players receive, without any player's view applied. */
  get state() {
    const state = structuredClone(this.current);
    delete state.seed;
    return state;
  }
  get phase() {
    return this.current.phase;
  }
  /** The player whose turn it is, in turn-based rules. */
  get currentPlayer() {
    return this.current.currentPlayerId;
  }
  get owner() {
    return this.current.ownerId;
  }
  /** The winners of the finished match; empty for a draw or while it plays. */
  get winners() {
    if (this.current.winnerPlayerIds) return [...this.current.winnerPlayerIds];
    return this.current.winnerPlayerId ? [this.current.winnerPlayerId] : [];
  }
  /** Seated players in join order, connected or not. */
  get players() {
    return this.current.players.map((player) => player.playerId);
  }
  get connected() {
    return this.current.players.filter((player) => player.connected).map((player) => player.playerId);
  }
  /** The room's clock in milliseconds. */
  get now() {
    return this.clock;
  }
  /** What one player receives of the game: their playerView, or G without one. undefined is a spectator. */
  view(playerId) {
    const shown = this.adapter.viewFor ? this.adapter.viewFor(this.current, playerId) : this.current;
    return shown.game === void 0 ? void 0 : structuredClone(shown.game);
  }
  /** The owner starts the match. A drop-in room starts its rounds by itself. */
  start(by = this.current.ownerId) {
    return this.command(by, { type: "start" });
  }
  /** The owner starts another match once one has finished. */
  restart(by = this.current.ownerId) {
    return this.command(by, { type: "restart" });
  }
  /** The owner removes a player. */
  kick(by, playerId) {
    return this.command(by, { type: "kick", payload: { playerId } });
  }
  /** A player makes a move of turn-based rules, as client.moves[name](args) sends it. */
  move(playerId, name, args = {}) {
    if (this.realtime) throw new Error("Realtime rules take input and actions, not moves.");
    return this.command(playerId, { type: "action", payload: { ...args, action: name } });
  }
  /** A player's latest input to realtime rules, as client.sendInput sends it. It counts until they miss five ticks. */
  input(playerId, value) {
    this.requireRealtime("input");
    this.requireConnected(playerId);
    this.adapter.validateInput?.(value, playerId);
    this.inputs.set(playerId, { input: structuredClone(value), at: this.clock });
    return this;
  }
  /** A one-off action to realtime rules, as client.sendAction sends it; the next tick reads it once. */
  action(playerId, value) {
    this.requireRealtime("actions");
    this.requireConnected(playerId);
    if (!this.adapter.validateAction) throw new Error("This game takes no actions.");
    this.adapter.validateAction(value, playerId);
    this.actions.push({ playerId, action: structuredClone(value) });
    return this;
  }
  /** Runs realtime rules for this many ticks, moving the clock one tick each. */
  tick(count = 1) {
    this.requireRealtime("ticks");
    if (!Number.isInteger(count) || count < 0) throw new Error("tick takes a whole number of ticks.");
    for (let index = 0; index < count; index++) {
      this.clock += this.tickMs;
      this.step();
      this.restartRound();
    }
    return this;
  }
  /**
   * Moves the clock: turn-based rules time out each turn whose deadline passes, realtime
   * rules tick as often as fit, and a finished drop-in round restarts after its pause.
   */
  advance(ms) {
    if (!Number.isFinite(ms) || ms < 0) throw new Error("advance takes milliseconds of zero or more.");
    if (this.realtime) {
      this.pending += ms;
      const ticks = Math.floor(this.pending / this.tickMs);
      this.pending -= ticks * this.tickMs;
      this.tick(ticks);
      this.clock += this.pending;
      this.pending = 0;
      this.restartRound();
      return this;
    }
    const end = this.clock + ms;
    while (this.current.phase === "playing" && this.current.turnDeadline <= end) {
      this.clock = Math.max(this.clock, this.current.turnDeadline);
      this.apply({ kind: "timeout" });
    }
    this.clock = end;
    this.restartRound();
    return this;
  }
  /** A player takes a seat, or reconnects to theirs. */
  join(playerId) {
    if (!playerId) throw new Error("A player needs an ID.");
    const seated = this.current.players.find((player) => player.playerId === playerId);
    if (seated) {
      seated.connected = true;
      return this;
    }
    if (this.current.players.length >= this.maxClients) throw new Error("The room is full.");
    if (this.current.phase !== "lobby" && !this.dropIn) throw new Error("This game has already started.");
    const state = structuredClone(this.current);
    state.players.push({ playerId, displayName: playerId, connected: true, x: 5 + state.players.length * 80 / this.maxClients, y: 5 });
    if (!state.ownerId && !this.dropIn) state.ownerId = playerId;
    this.current = state;
    if (state.phase === "playing") this.apply({ kind: "join", playerId });
    if (this.dropIn && this.current.phase === "lobby" && this.enoughPlayers()) this.startRound();
    return this;
  }
  /**
   * A player's connection closes. Before a match, and in a drop-in room, they give up
   * their seat; during a match their seat waits for them, and turn timeouts skip them.
   */
  leave(playerId) {
    const seated = this.current.players.find((player) => player.playerId === playerId);
    if (!seated) throw new Error(`${playerId} is not in the room.`);
    this.inputs.delete(playerId);
    let state = structuredClone(this.current);
    state.players.find((player) => player.playerId === playerId).connected = false;
    if (state.phase === "lobby" || this.dropIn) {
      state.players = state.players.filter((player) => player.playerId !== playerId);
      if (state.ownerId === playerId) state.ownerId = state.players[0]?.playerId ?? "";
      if (!state.players.length) state.phase = "closed";
      else if (state.phase === "playing") {
        this.current = state;
        this.apply({ kind: "leave", playerId });
        state = this.current;
        if (this.dropIn && state.phase === "playing" && !this.enoughPlayers()) state = { ...state, phase: "lobby" };
      }
    }
    this.current = state;
    return this;
  }
  command(playerId, command) {
    this.requireConnected(playerId);
    const before = this.current;
    const full = { commandId: `simulated-${++this.commands}`, expectedSequence: 0, ...command };
    if (command.type === "start" || command.type === "restart") this.current = { ...this.current, seed: this.seed };
    try {
      this.apply({ kind: "command", playerId, command: full });
    } catch (cause) {
      this.current = before;
      throw cause;
    }
    if (command.type === "start" || command.type === "restart") this.roundBegan();
    return this;
  }
  apply(request) {
    const reply = runHostRequest(this.adapter, { requestId: "simulated", state: this.current, now: this.clock, ...request }, false);
    if (reply.error !== void 0 || !reply.state) throw new Error(reply.error ?? "The rules refused the request.");
    this.current = reply.state;
    this.noteFinish();
  }
  step() {
    if (this.current.phase !== "playing" || !this.adapter.step) return;
    const lifetime = Math.max(250, 5 * this.tickMs);
    for (const [playerId, held] of this.inputs) if (this.clock - held.at > lifetime) this.inputs.delete(playerId);
    const actions = this.actions;
    this.actions = [];
    this.current = this.adapter.step(this.current, this.inputs, this.clock, this.tickMs / 1e3, actions);
    this.noteFinish();
  }
  startRound(finished) {
    const state = { ...structuredClone(this.current), phase: "playing", winnerPlayerId: "", currentPlayerId: "", seed: this.seed };
    delete state.winnerPlayerIds;
    this.current = state;
    this.apply({ kind: "round", ...finished ? { finished } : {} });
    this.roundBegan();
  }
  /** Every round starts clean: no input or action carries over. */
  roundBegan() {
    this.inputs.clear();
    this.actions = [];
    this.finishedAt = void 0;
  }
  noteFinish() {
    if (this.current.phase === "finished") this.finishedAt ??= this.clock;
  }
  restartRound() {
    if (!this.dropIn || this.current.phase !== "finished" || this.finishedAt === void 0) return;
    if (this.clock - this.finishedAt < SIMULATED_ROUND_RESTART_MS) return;
    if (this.enoughPlayers()) this.startRound(structuredClone(this.current));
    else {
      this.current = { ...this.current, phase: "lobby" };
      this.finishedAt = void 0;
    }
  }
  enoughPlayers() {
    return this.connected.length >= this.adapter.players.min;
  }
  requireConnected(playerId) {
    const seated = this.current.players.find((player) => player.playerId === playerId);
    if (!seated) throw new Error(`${playerId} is not in the room.`);
    if (!seated.connected) throw new Error(`${playerId} is not connected.`);
  }
  requireRealtime(what) {
    if (!this.realtime) throw new Error(`Turn-based rules take moves, not ${what}.`);
  }
};
var REGISTRY_KEY = "__OHMYGAME_RULES_TESTS__";
async function runRulesTests(tests, onStart) {
  const results = [];
  for (const { name, run } of tests) {
    onStart?.(name);
    const started = Date.now();
    try {
      await run();
      results.push({ name, ok: true, ms: Date.now() - started });
    } catch (cause) {
      results.push({ name, ok: false, error: cause instanceof Error ? cause.message : String(cause), ms: Date.now() - started });
    }
  }
  return results;
}
var ownTests;
function test(name, run) {
  if (!name || typeof run !== "function") throw new Error("test takes a name and a function.");
  const registry = globalThis[REGISTRY_KEY];
  if (registry) {
    registry.tests.push({ name, run });
    return;
  }
  if (!ownTests) {
    ownTests = [];
    const tests = ownTests;
    setTimeout(() => {
      void runRulesTests(tests).then((results) => {
        for (const result of results) console.log(`${result.ok ? "ok" : "FAILED"} - ${result.name}${result.error ? `
  ${result.error}` : ""}`);
        const failed = results.filter((result) => !result.ok).length;
        console.log(`${results.length - failed} passed, ${failed} failed`);
        const scope = globalThis;
        if (failed && scope.process) scope.process.exitCode = 1;
      });
    }, 0);
  }
  ownTests.push({ name, run });
}
function simulateRoom(rules, options) {
  return new SimulatedRoom(rules, options);
}
export {
  SIMULATED_ROUND_RESTART_MS,
  SimulatedRoom,
  runRulesTests,
  simulateRoom,
  test
};
