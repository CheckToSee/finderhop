if status is-interactive; and command -q finder
    function __finder_visit --on-variable PWD
        finder visit "$PWD"
    end

    function __finder_complete
        set -l words (commandline -opc) (commandline -ct)
        set -e words[1]
        argparse v/vim l/list p/project -- $words 2>/dev/null
        or return

        set -l kind --folders
        set -q _flag_vim; and set kind --files
        set -l scope
        set -q _flag_project; and set scope --project
        finder search $scope $kind --limit 8 -- $argv 2>/dev/null | string replace -- "$HOME/" '~/'
    end

    complete -c f --no-files
    complete -c f --keep-order -n 'not __fish_contains_opt -s l list' -a '(__finder_complete)'
    complete -c f -s v -l vim -d 'Open the best file in Vim'
    complete -c f -s l -l list -d 'List the best matches'
    complete -c f -s p -l project -d 'Only search the current git project'
end
