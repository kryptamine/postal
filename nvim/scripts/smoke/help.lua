-- `:help postal` documents every command, option and key the plugin has.
local fail = (...).fail

-- `:helptags` writes beside the doc: a copy keeps the tags out of the tree.
local root = vim.fn.tempname()
vim.fn.mkdir(root .. "/doc", "p")
vim.fn.writefile(vim.fn.readfile("../doc/postal.txt"), root .. "/doc/postal.txt")
vim.cmd.helptags(root .. "/doc")
vim.opt.runtimepath:prepend(root)

local tags = {}
for _, line in ipairs(vim.fn.readfile(root .. "/doc/tags")) do
	tags[line:match("^[^\t]+")] = true
end

local wanted = {}
for _, file in ipairs(vim.fn.glob("../lua/postal/*.lua", false, true)) do
	for name in table.concat(vim.fn.readfile(file), "\n"):gmatch('create_user_command%(buf, "(%w+)"') do
		table.insert(wanted, ":" .. name)
	end
end

for name in pairs(require("postal.config").options) do
	table.insert(wanted, "postal-config-" .. name)
end

for _, name in ipairs({ "keys", "prompts" }) do
	table.insert(wanted, "postal-config-" .. name)
end

for _, tag in ipairs(wanted) do
	if not tags[tag] then
		fail("doc/postal.txt has no *" .. tag .. "*")
	end
end

local doc = table.concat(vim.fn.readfile(root .. "/doc/postal.txt"), "\n")
for name in pairs(require("postal.keys").lhs) do
	if not doc:find("`" .. name .. "`", 1, true) then
		fail("doc/postal.txt lists no key `" .. name .. "`")
	end
end
