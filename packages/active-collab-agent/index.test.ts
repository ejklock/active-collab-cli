import assert from "node:assert/strict"
import { test } from "node:test"
import { readFileSync } from "node:fs"
import { execFileSync } from "node:child_process"
import { fileURLToPath } from "node:url"
import plugin, { server } from "./index.ts"

const skillsDir = fileURLToPath(new URL("./skills", import.meta.url))

const run = async (config: Record<string, any>) => {
  const hooks = await server()
  await hooks.config(config)
  return config
}

test("an empty config gets the default ac server and the skills directory", async () => {
  const config = await run({})
  assert.deepEqual(config.mcp["active-collab"], { type: "local", command: ["ac", "mcp"] })
  assert.deepEqual(config.skills.paths, [skillsDir])
})

test("a user active-collab entry is left unchanged", async () => {
  const user = { type: "local", command: ["/opt/ac", "mcp"], environment: { A: "1" }, timeout: 20000, enabled: false }
  const config = await run({ mcp: { "active-collab": structuredClone(user) } })
  assert.deepEqual(config.mcp["active-collab"], user)
})

test("another user MCP entry is left unchanged", async () => {
  const other = { type: "local", command: ["x"] }
  const config = await run({ mcp: { other: structuredClone(other) } })
  assert.deepEqual(config.mcp.other, other)
  assert.deepEqual(config.mcp["active-collab"], { type: "local", command: ["ac", "mcp"] })
})

test("existing skills paths and keys are kept and the directory is appended", async () => {
  const config = await run({ skills: { paths: ["/a"], urls: ["u"] } })
  assert.deepEqual(config.skills, { paths: ["/a", skillsDir], urls: ["u"] })
})

test("running the hook twice lists the skills directory once", async () => {
  const config = await run({})
  await run(config)
  assert.deepEqual(config.skills.paths, [skillsDir])
})

type SkillInfo = { id: string; name: string; description?: string; autoinvoke?: boolean; path: string; content: string }

const skillFile = fileURLToPath(new URL("./skills/active-collab/SKILL.md", import.meta.url))

const runSetup = async (mcp: Record<string, unknown> = {}, skills: Record<string, SkillInfo> = {}, passes = 1, failure: { mcp?: Error; skill?: Error } = {}) => {
  const calls = { mcp: 0, skill: 0 }
  let adds = 0
  const tick = () => new Promise((resolve) => setTimeout(resolve, 0))
  const ctx = {
    mcp: {
      transform: async (fn: (e: unknown) => void): Promise<unknown> => {
        calls.mcp += 1
        await tick()
        if (failure.mcp) throw failure.mcp
        fn({ get: (n: string) => mcp[n], set: (n: string, c: unknown) => void (mcp[n] = c) })
        return {}
      },
    },
    skill: {
      transform: async (fn: (d: unknown) => void): Promise<unknown> => {
        calls.skill += 1
        await tick()
        if (failure.skill) throw failure.skill
        fn({ get: (id: string) => skills[id], add: (i: SkillInfo) => void ((adds += 1), (skills[i.id] = i)), list: () => Object.values(skills) })
        return {}
      },
    },
  }
  for (let pass = 0; pass < passes; pass += 1) await plugin.setup(ctx as never)
  return { mcp, skills, calls, adds: () => adds }
}

test("the default export has the id active-collab, a setup function and the named server", () => {
  assert.equal(plugin.id, "active-collab")
  assert.equal(typeof plugin.setup, "function")
  assert.equal(plugin.server, server)
})

test("setup registers the default ac server on an empty MCP editor", async () => {
  const { mcp } = await runSetup()
  assert.deepEqual(mcp["active-collab"], { type: "local", command: ["ac", "mcp"] })
})

test("setup leaves a user active-collab entry unchanged", async () => {
  const user = { type: "local", command: ["/opt/ac", "mcp"], environment: { A: "1" }, timeout: 20000, enabled: false }
  const { mcp } = await runSetup({ "active-collab": structuredClone(user) })
  assert.deepEqual(mcp["active-collab"], user)
})

test("setup leaves another user MCP entry unchanged", async () => {
  const other = { type: "local", command: ["x"] }
  const { mcp } = await runSetup({ other: structuredClone(other) })
  assert.deepEqual(mcp.other, other)
})

test("setup adds the shipped skill, read from its SKILL.md, to an empty draft", async () => {
  const raw = readFileSync(skillFile, "utf8")
  const description = /^description: (.+)$/m.exec(raw)![1]
  const { skills } = await runSetup()
  const info = skills["active-collab"]
  assert.deepEqual(Object.keys(skills), ["active-collab"])
  assert.deepEqual(
    { id: info.id, name: info.name, description: info.description, path: info.path },
    { id: "active-collab", name: "active-collab", description, path: skillFile },
  )
  assert.equal("autoinvoke" in info, false)
  assert.ok(info.content.length > 0)
  assert.equal(info.content, raw.slice(raw.indexOf("\n---", 3) + 4).replace(/^\n+/, ""))
})

test("setup leaves a user skill with the same id unchanged and adds nothing", async () => {
  const user = { id: "active-collab", name: "mine", path: "/u/SKILL.md", content: "x" }
  const { skills } = await runSetup({}, { "active-collab": structuredClone(user) })
  assert.deepEqual(skills, { "active-collab": user })
})

test("setup keeps another listed skill", async () => {
  const other = { id: "other", name: "other", path: "/o/SKILL.md", content: "y" }
  const { skills } = await runSetup({}, { other: structuredClone(other) })
  assert.deepEqual(skills.other, other)
  assert.ok(skills["active-collab"])
})

test("running setup twice on one draft keeps a single active-collab skill", async () => {
  const { skills } = await runSetup({}, {}, 2)
  assert.deepEqual(Object.keys(skills), ["active-collab"])
})

test("setup calls each transform once per run", async () => {
  assert.deepEqual((await runSetup()).calls, { mcp: 1, skill: 1 })
  assert.deepEqual((await runSetup({}, {}, 2)).calls, { mcp: 2, skill: 2 })
})

test("setup adds the shipped skill exactly once to an empty draft", async () => {
  assert.equal((await runSetup()).adds(), 1)
})

test("running setup twice on one draft adds the shipped skill once in total", async () => {
  assert.equal((await runSetup({}, {}, 2)).adds(), 1)
})

test("setup does not add the shipped skill when the draft holds a user active-collab skill", async () => {
  const user = { id: "active-collab", name: "mine", path: "/u/SKILL.md", content: "x" }
  assert.equal((await runSetup({}, { "active-collab": user })).adds(), 0)
})

test("setup rejects with the error when the MCP transform rejects", async () => {
  const error = new Error("mcp transform failed")
  await assert.rejects(runSetup({}, {}, 1, { mcp: error }), error)
})

test("setup rejects with the error when the skill transform rejects", async () => {
  const error = new Error("skill transform failed")
  await assert.rejects(runSetup({}, {}, 1, { skill: error }), error)
})

test("the skill info does not depend on the working directory", () => {
  const probe = `import plugin from ${JSON.stringify(new URL("./index.ts", import.meta.url).href)}
const s = new Map(); await plugin.setup({ mcp: { transform: async () => ({}) }, skill: { transform: async (fn) => { fn({ get: (i) => s.get(i), add: (i) => s.set(i.id, i) }); return {} } } })
process.stdout.write(JSON.stringify(s.get("active-collab")))`
  const out = execFileSync(process.execPath, ["--input-type=module", "-e", probe], { cwd: "/", encoding: "utf8" })
  assert.equal(JSON.parse(out).path, skillFile)
})
