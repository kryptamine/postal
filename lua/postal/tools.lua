-- The tools Postal's MCP server offers an agent over one mail (ADR 0020),
-- a set for each kind of mail: what MCP lists, which permission requests
-- they answer to, and their runs, each of which calls `respond(text, failure)`
-- once.
local mail = require("postal.mail")

local M = {}

local fetch_attachment = {
	description = "Fetch an attachment of a Message in the Thread into a file of your working directory; "
		.. "answers with its path, for you to read it with your own tools.",
	inputSchema = {
		type = "object",
		properties = {
			message = { type = "string", description = "The Message's ID, from its Attachment line in the Thread." },
			number = { type = "integer", description = "The attachment's number on that line." },
		},
		required = { "message", "number" },
	},
	run = function(chat, args, respond)
		-- Past the ID's own alphabet, `message` could be a flag of the command.
		if type(args.message) ~= "string" or not args.message:match("^m%w+$") then
			respond(nil, "`message` must be a Message's ID")
			return
		end

		if type(args.number) ~= "number" or args.number < 1 or args.number % 1 ~= 0 then
			respond(nil, "`number` must be a whole number from 1")
			return
		end

		chat:fetch_attachment(args.message, args.number, respond)
	end,
}

M.draft = {
	fetch_attachment = fetch_attachment,
	read_draft = {
		description = "The body of the email Draft as it stands, without its headers.",
		inputSchema = { type = "object" },
		run = function(chat, _, respond)
			respond(chat:body())
		end,
	},
	write_draft = {
		description = "Replace the Draft's body; the user reviews the change hunk by hunk.",
		inputSchema = {
			type = "object",
			properties = { body = { type = "string", description = "The whole new body." } },
			required = { "body" },
		},
		run = function(chat, args, respond)
			if type(args.body) ~= "string" then
				respond(nil, "`body` must be a string")
				return
			end

			chat:propose(args.body)
			respond("The new body is in the Draft for the user's review.")
		end,
	},
}

M.signature = {
	read_signature = {
		description = "The email signature as it stands.",
		inputSchema = { type = "object" },
		run = function(chat, _, respond)
			respond(chat:body())
		end,
	},
	write_signature = {
		description = "Replace the signature; the user reviews the change hunk by hunk.",
		inputSchema = {
			type = "object",
			properties = { signature = { type = "string", description = "The whole new signature." } },
			required = { "signature" },
		},
		run = function(chat, args, respond)
			if type(args.signature) ~= "string" then
				respond(nil, "`signature` must be a string")
				return
			end

			chat:propose(args.signature)
			respond("The new signature is in the editor for the user's review.")
		end,
	},
}

M.message = {
	fetch_attachment = fetch_attachment,
	read_message = {
		description = "The email Message the user reads: its headers, then its body as text.",
		inputSchema = { type = "object" },
		run = function(chat, _, respond)
			respond(mail.parse(chat.mail):whole())
		end,
	},
}

--- Each tool of `set` as MCP's `tools/list` gives it, by name.
function M.list(set)
	local list = {}
	for name, tool in vim.spairs(set) do
		table.insert(list, { name = name, description = tool.description, inputSchema = tool.inputSchema })
	end

	return list
end

--- Whether permission request `call` is for a tool of `set`, known by its
--- exact name: Claude's `_meta`, else the title an older adapter sets to it.
function M.asked(set, call)
	local meta = call._meta and call._meta.claudeCode
	local name = meta and meta.toolName or call.title or ""
	return set[(name:gsub("^mcp__postal__", ""))] ~= nil
end

--- Runs tool `name` of `chat`'s kind, which answers by `respond(text, failure)`.
function M.run(chat, name, args, respond)
	local tool = chat.kind.tools[name]
	if tool then
		tool.run(chat, args, respond)
	else
		respond(nil, "no tool " .. tostring(name))
	end
end

return M
