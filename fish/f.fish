function f --description 'Jump to the best matching folder'
    if not set -q argv[1]
        cd
        return
    end

    set -l folder (finder jump "$argv" | string collect)
    and cd $folder
end
