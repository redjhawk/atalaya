# shellcheck shell=bash
# Local extensions of the agent factory, sourced by load_config after config.sh (see README.md in this folder).

# Factory 0.7.0 with FACTORY_COMPONENTS: `factory setup` (the "Prepare" step of factory.yml, run before the change
# is bound to a component) calls project_setup with no component active, which is an empty default. The locator's
# Gradle dependencies were then never fetched, and its offline suite could not run (#112). Until the factory core
# does it: with no component active, project_setup prepares every component, each in a subshell with its own
# settings. Once a change is bound, activate_component replaces this function with that component's own.
if components_declared && [ -z "${COMPONENT:-}" ]; then
  project_setup() {
    local name
    for name in $(component_names); do
      (activate_component "$name" && project_setup) || return 1
    done
  }
fi
