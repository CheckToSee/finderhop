if status is-interactive; and command -q finder
    function __finder_visit --on-variable PWD
        finder visit "$PWD"
    end

    function __finder_complete
        set -l words (commandline -opc) (commandline -ct)
        set -e words[1]
        finder search --folders --limit 8 -- $words 2>/dev/null | string replace -- "$HOME/" '~/'
    end

    complete -c f --no-files --keep-order -a '(__finder_complete)'
end
