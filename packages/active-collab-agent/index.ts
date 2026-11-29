import { readFileSync } from "node:fs"
import { fileURLToPath } from "node:url"

type McpEditor = {
  get(name: string): unknown
  set(name: string, config: McpEntry): void
}
type SkillInfo = { id: string; name: string; description?: string; path: string; content: string }
type SkillDraft = { get(id: string): unknown; add(info: SkillInfo): void }
type PluginContext = {
  mcp: { transform(edit: (editor: McpEditor) => void): Promise<unknown> }
  skill: { transform(edit: (draft: SkillDraft) => void): Promise<unknown> }
}

type McpEntry = { type: "local"; command: string[] } & Record<string, unknown>
type OpencodeConfig = {
  mcp?: Record<string, McpEntry>
  skills?: { paths?: string[] }
}

const skillsDir = fileURLToPath(new URL("./skills", import.meta.url))

// The skill editor accepts a built skill, not a directory, so the one shipped
// SKILL.md is read here; its frontmatter is single-line `key: value` pairs.
const readShippedSkill = (): SkillInfo => {
  const path = fileURLToPath(new URL("./skills/active-collab/SKILL.md", import.meta.url))
  const raw = readFileSync(path, "utf8")
  const end = raw.indexOf("\n---", 3)
  const field = (key: string) => new RegExp(`^${key}: (.+)$`, "m").exec(raw.slice(0, end))?.[1]
  return {
    id: "active-collab",
    name: field("name") ?? "active-collab",
    description: field("description"),
    path,
    content: raw.slice(end + 4).replace(/^\n+/, ""),
  }
}

// OpenCode 1.x registers an MCP server and a skills directory by mutating the
// merged config in the `config` hook; OpenCode 2.x ignores this factory and
// loads the default export below instead. A user's own `active-collab` entry
// wins over the default, and the skills directory is listed once however often
// the hook runs.
export const server = async () => ({
  config: async (config: OpencodeConfig): Promise<void> => {
    config.mcp = { "active-collab": { type: "local", command: ["ac", "mcp"] }, ...config.mcp }
    const paths = config.skills?.paths ?? []
    config.skills = { ...config.skills, paths: paths.includes(skillsDir) ? paths : [...paths, skillsDir] }
  },
})

// OpenCode 2.x registers an MCP server and a skill only through the
// editors handed to `transform`. The named `server` export stays on the
// default export for OpenCode 1.x.
export default {
  id: "active-collab",
  server,
  async setup(ctx: PluginContext): Promise<void> {
    await ctx.mcp.transform((editor) => {
      if (editor.get("active-collab") === undefined) editor.set("active-collab", { type: "local", command: ["ac", "mcp"] })
    })
    await ctx.skill.transform((draft) => {
      if (draft.get("active-collab") === undefined) draft.add(readShippedSkill())
    })
  },
}
