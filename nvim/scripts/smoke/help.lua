-- `:help postal` documents every option and key of `setup()`; the sections
-- that open a buffer check its commands.
local s = ...
local fail = s.fail

for _, name in ipairs(vim.list_extend(vim.tbl_keys(require("postal.config").options), { "keys", "prompts" })) do
	if not s.help_tags["postal-config-" .. name] then
		fail("doc/postal.txt has no *postal-config-" .. name .. "*")
	end
end

local doc = table.concat(vim.fn.readfile("../doc/postal.txt"), "\n")
for name in pairs(require("postal.keys").lhs) do
	if not doc:find("`" .. name .. "`", 1, true) then
		fail("doc/postal.txt lists no key `" .. name .. "`")
	end
end
