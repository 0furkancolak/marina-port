# Completion for marina-port in fish.
function __marina_port_uses
    set -l command (commandline -opc)[2]
    # Without a command name it lists.
    if not contains -- "$command" watch kill info connections free wait open completions
        set command list
    end
    contains -- $command $argv
end

complete -c marina-port -f
complete -c marina-port -n __fish_is_first_arg -a list -d 'List listening ports'
complete -c marina-port -n __fish_is_first_arg -a watch -d 'Refresh the list on screen'
complete -c marina-port -n __fish_is_first_arg -a kill -d 'Close the processes that hold ports'
complete -c marina-port -n __fish_is_first_arg -a info -d 'Show everything known about the processes that hold ports'
complete -c marina-port -n __fish_is_first_arg -a connections -d 'List connections'
complete -c marina-port -n __fish_is_first_arg -a free -d 'Print the first free TCP port'
complete -c marina-port -n __fish_is_first_arg -a wait -d 'Wait until a port is open or free'
complete -c marina-port -n __fish_is_first_arg -a open -d 'Open a local port in the browser'
complete -c marina-port -n __fish_is_first_arg -a completions -d 'Print a completion script'
complete -c marina-port -n __fish_is_first_arg -l help -d 'Show the help'
complete -c marina-port -n __fish_is_first_arg -l version -d 'Show the version'

complete -c marina-port -n '__marina_port_uses list watch kill info connections wait' -l udp -d 'UDP instead of TCP'
complete -c marina-port -n '__marina_port_uses list watch connections' -l process -x -d 'Only processes with this name'
complete -c marina-port -n '__marina_port_uses list watch' -l exposed -d 'Only what other machines may reach'
complete -c marina-port -n '__marina_port_uses list watch' -l wide -d 'Add user and directory'
complete -c marina-port -n '__marina_port_uses list watch' -l notes -d 'Add what usually runs on the port'
complete -c marina-port -n '__marina_port_uses list' -l group -d 'Show each process once'
complete -c marina-port -n '__marina_port_uses list info connections' -l json -d 'Print JSON'
complete -c marina-port -n '__marina_port_uses watch' -l interval -x -d 'Seconds between refreshes'
complete -c marina-port -n '__marina_port_uses kill' -l force -d 'Ask again and send SIGKILL if needed'
complete -c marina-port -n '__marina_port_uses kill' -l yes -d 'Do not ask'
complete -c marina-port -n '__marina_port_uses free' -l from -x -d 'First port to try'
complete -c marina-port -n '__marina_port_uses wait' -l until -x -a 'open free' -d 'What to wait for'
complete -c marina-port -n '__marina_port_uses wait' -l timeout -x -d 'Seconds until it gives up'
complete -c marina-port -n '__marina_port_uses completions' -a 'bash zsh fish'
