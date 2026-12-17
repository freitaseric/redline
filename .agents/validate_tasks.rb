#!/usr/bin/env ruby
# Valida tasks/**/*.yaml contra o schema (subconjunto usado) e as regras de fluxo.
require "json"
require "yaml"
Encoding.default_external = Encoding::UTF_8
Dir.chdir(File.join(__dir__, ".."))
schema = JSON.parse(File.read(".agents/schemas/task.schema.json"))
props = schema["properties"]
errors = []
tasks = {}

Dir["tasks/{backlog,ready,completed}/*.yaml"].sort.each do |path|
  t = YAML.safe_load(File.read(path))
  err = ->(m) { errors << "#{path}: #{m}" }
  next err.("not a mapping") unless t.is_a?(Hash)
  (schema["required"] - t.keys).each { |k| err.("missing #{k}") }
  (t.keys - props.keys).each { |k| err.("unknown field #{k}") }
  t.each do |k, v|
    rule = props[k] or next
    err.("invalid #{k}: #{v.inspect}") if rule["enum"] && !rule["enum"].include?(v)
    err.("#{k} must be a string") if rule["type"] == "string" && !v.is_a?(String)
    err.("#{k} must be a list of strings") if rule["type"] == "array" && !(v.is_a?(Array) && v.all?(String))
    err.("#{k} is empty") if rule["minItems"] && v.respond_to?(:size) && v.size < rule["minItems"]
  end
  err.("id differs from file name") unless File.basename(path, ".yaml") == t["id"]
  folder = { "BACKLOG" => "backlog", "ACCEPTED" => "completed" }.fetch(t["status"], "ready")
  err.("status #{t['status']} belongs in tasks/#{folder}") unless path.split("/")[1] == folder
  err.("ACCEPTED needs a reviewer") if t["status"] == "ACCEPTED" && !t["reviewer"]
  err.("reviewer equals assignee") if t["reviewer"] && t["reviewer"] == t["assignee"] && t["assignee"] != "human"
  errors << "#{path}: duplicate id" if tasks.key?(t["id"])
  tasks[t["id"]] = t
end

seen = {}
visit = lambda do |id, stack|
  return errors << "dependency cycle: #{(stack + [id]).join(' > ')}" if stack.include?(id)
  return if seen[id]
  Array(tasks[id]["dependencies"]).each do |d|
    next errors << "#{id}: unknown dependency #{d}" unless tasks[d]
    visit.(d, stack + [id])
  end
  seen[id] = true
end
tasks.each do |id, t|
  visit.(id, [])
  next if %w[BACKLOG BLOCKED REJECTED].include?(t["status"])
  Array(t["dependencies"]).each { |d| errors << "#{id}: #{d} is not ACCEPTED" unless tasks.dig(d, "status") == "ACCEPTED" }
end

abort errors.join("\n") unless errors.empty?
puts "OK: #{tasks.size} tasks"
