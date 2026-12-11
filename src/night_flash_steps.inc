; Eight sweep intervals. Four flashes alternate the two ends of the beam.
; State is twice the displayed tile offset. A miss and a win allow a new run.
flash_steps:
.repeat 8, phase
    .repeat 8, step
        .if step = 1 .or step = 3
            .if phase = 0 .or phase = 7
                .word (step+1)*2
            .else
                .word 10
            .endif
        .elseif phase = 3 .or phase = 4
            .if step = 2
                .word 6
            .else
                .word 2
            .endif
        .else
            .word 10
        .endif
    .endrepeat
.endrepeat
