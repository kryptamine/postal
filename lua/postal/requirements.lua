-- What the plugin needs outside Neovim, and what to tell the user when it
-- is missing: shared by the chat and `:checkhealth postal`.
local M = {}

--- What to tell the user when agent `name` cannot start; nil when it can.
--- It downloads nothing: what runs beside the mail is the user's to install.
function M.missing(name, spec)
	local program = spec.cmd[1]
	if vim.fn.executable(program) == 1 then
		return nil
	end

	local lines = { ("%s needs `%s`, which is not on PATH."):format(name, program) }
	if spec.npm then
		table.insert(lines, "Install it: npm install -g " .. spec.npm)
	end

	if spec.url then
		table.insert(lines, "Download it: " .. spec.url)
	end

	table.insert(lines, ("Installed elsewhere? Point `agents.%s.cmd` in setup() at it."):format(name))
	return table.concat(lines, "\n")
end

local function unscoped(name)
	return type(name) == "string" and name:match("^@[^/]+/(.+)$") or nil
end

--- What to say when agent `spec` fails to start with ACP error `failed`,
--- given the `agentInfo` it named itself with in `initialize`, if any.
function M.failed(spec, failed, info)
	local why = "The agent failed to start: " .. tostring(failed.message)
	-- Often a bare "Internal error", the cause in `data.details`.
	local details = type(failed.data) == "table" and failed.data.details
	if type(details) == "string" then
		why = why .. ": " .. details
	end

	-- The same package under an old scope is a release from before it moved.
	local name = info and info.name
	local moved = spec.npm and name ~= spec.npm and unscoped(name) and unscoped(name) == unscoped(spec.npm)
	if not moved then
		return why
	end

	return ("%s\nThis is %s, now %s: npm install -g %s"):format(why, name, spec.npm, spec.npm)
end

--- What a failed `postal <command>`, run as `cmd`, means for the user.
function M.command(cmd, command, stderr)
	if vim.fn.executable(cmd) == 0 then
		return ("`%s` is not on PATH: install Postal, or set `cmd` in setup()."):format(cmd)
	end

	if stderr:find("unrecognized subcommand", 1, true) then
		return ("`%s` predates `postal %s`: install a newer Postal."):format(cmd, command)
	end

	return vim.trim(stderr)
end

return M
