function f --description 'Jump to a folder, or open or list files'
    argparse --name=f --exclusive=v,l v/vim l/list -- $argv
    or return

    if not set -q argv[1]
        if set -q _flag_vim; or set -q _flag_list
            echo 'usage: f [-v | -l] <words>' >&2
            return 2
        end
        cd
        return
    end

    if set -q _flag_list
        finder search --limit 10 -- $argv
        return
    end

    if set -q _flag_vim
        set -l file $argv[-1]
        # A file picked from the completion menu is already a full path.
        if not string match -q '/*' -- $file; or not test -f $file
            set file (finder search --files --limit 1 -- $argv | string collect)
            or return
        end
        vim $file
        return
    end

    set -l folder $argv[-1]
    if not string match -q '/*' -- $folder; or not test -d $folder
        set folder (finder search --folders --limit 1 -- $argv | string collect)
        or return
    end
    cd $folder
end
