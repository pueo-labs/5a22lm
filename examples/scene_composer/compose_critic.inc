; Critic and revisions. Mirrors critic, seams, runs and revise in
; composer_ref.rs. Penalties are hundredths; score = 100 - sum / 4.
CR_I = U0
CR_J = U1
CR_OI = U2
CR_OJ = U3
CR_N = U4
CR_BAD = U5
CR_X = U6
CR_END = U7
CR_F = U8
CR_L = U9
CR_R = U10
CR_SUM = U11
CR_M = U12
CR_FIRST = U13
CR_C = U14
CR_RUN = U15
RV_ROOT = $0760
RV_PC = $0762
RV_RX = $0764
RV_T = $0766
RV_DX = $0768
RV_BEST = $076a
RV_BI = $076c
RV_I = $076e
RV_W = $0770
RV_X0 = $0772
RV_X = $0774
RV_HI = $0776
RV_N = $0778
RV_XS = $0780                 ; 8 words
RV_LAND = $0790
RV_SKY = $0792
RV_J = $0794

; Record issue: A kind, X object, Y cell, CR_M penalty (kept when > 1).
.proc push_issue
    .a16
    .i16
    pha
    lda CR_M
    cmp #2
    bcs :+
    pla
    rts
:   cmp #256
    bcc :+
    lda #255
    sta CR_M
:   phx
    lda ISSUE_N
    cmp #128
    bcc :+
    plx
    pla
    rts
:   asl a
    asl a
    asl a
    tax
    tya
    sta a:ISSUES+2,x
    lda CR_M
    sta a:ISSUES+4,x
    pla
    sep #$20
    .a8
    sta a:ISSUES+1,x
    pla
    sta a:ISSUES,x
    pla
    rep #$20
    .a16
    inc ISSUE_N
    rts
.endproc

; Box helpers for object offset X.
.proc obj_cx
    .a16
    .i16
    lda a:OBJS+O_W,x
    and #$00ff
    lsr a
    clc
    adc a:OBJS+O_X,x
    rts
.endproc
.proc obj_foot
    .a16
    .i16
    lda a:OBJS+O_H,x
    and #$00ff
    clc
    adc a:OBJS+O_Y,x
    dec a
    rts
.endproc

; Penalty from distance A: min(A * 100 / X, 100).
.proc scaled
    .a16
    .i16
    phx
    ldx #100
    jsr mul16
    plx
    jsr div32
    cmp #101
    bcc :+
    lda #100
:   rts
.endproc

; Score in A; the issue list in ISSUES.
.proc critic
    .a16
    .i16
    jsr s_yield                ; the show gets its field
    inc EVALS
    stz ISSUE_N
    ; Rule of thirds for the primary subject.
    lda PRIMARY
    OBJOFF
    lda a:OBJS+O_W,x
    and #$00ff
    cmp #140
    bcs @horizon
    jsr obj_cx
    sta CR_X
    sec
    sbc #85
    jsr abs16
    sta CR_N
    lda CR_X
    sec
    sbc #171
    jsr abs16
    cmp CR_N
    bcc :+
    lda CR_N
:   ldx #43
    jsr scaled
    sta CR_M
    asl a
    asl a
    asl a
    sec
    sbc CR_M                   ; 7 * pen
    ldx #10
    jsr div16
    sta CR_M
    lda #I_THIRDS
    ldx PRIMARY
    ldy #NONE
    jsr push_issue
@horizon:
    lda KIT
    cmp #KIT_COAST
    bne @objects
    lda BLOCKOUT
    and #$00ff
    lsr a
    asl a
    tax
    lda f:horizon_rows,x
    sta CR_X
    sec
    sbc #53
    jsr abs16
    sta CR_N
    lda CR_X
    sec
    sbc #107
    jsr abs16
    cmp CR_N
    bcc :+
    lda CR_N
:   ldx #27
    jsr scaled
    lsr a
    sta CR_M
    lda #I_HORIZON
    ldx #$ff
    ldy #NONE
    jsr push_issue
@objects:
    stz CR_I
@obj:
    lda NOBJ
    and #$00ff
    cmp CR_I
    bne :+
    jmp @pairs
:   lda CR_I
    jsr is_dependent
    bcc :+
    jmp @edge
:   lda CR_I
    OBJOFF
    stx CR_OI
    lda a:OBJS+O_GROUND,x
    and #$00ff
    cmp #3
    bcc :+
    jmp @edge
:   lda a:OBJS+O_FLAGS,x
    and #F_BG
    beq :+
    jmp @edge
:   lda a:OBJS+O_EMBED,x
    and #$00ff
    cmp #4
    bcc :+
    lda #4
:   sta CR_F
    lda a:OBJS+O_H,x
    and #$00ff
    clc
    adc a:OBJS+O_Y,x
    sec
    sbc CR_F
    sta CR_F
    lda a:OBJS+O_W,x
    and #$00ff
    sta CR_END
    lsr a
    lsr a
    clc
    adc a:OBJS+O_X,x
    sta CR_X
    lda CR_END
    asl a
    clc
    adc CR_END
    lsr a
    lsr a
    clc
    adc a:OBJS+O_X,x
    sta CR_END
    stz CR_N
    stz CR_BAD
@gscan:
    lda CR_END
    sec
    sbc CR_X
    BLTS @gdone
    inc CR_N
    lda CR_X
    ldy CR_F
    jsr mat_at
    pha
    ldx CR_OI
    lda a:OBJS+O_GROUND,x
    and #$00ff
    tax
    pla
    jsr ground_ok
    bcc :+
    inc CR_BAD
:   lda CR_X
    clc
    adc #4
    sta CR_X
    bra @gscan
@gdone:
    lda CR_BAD
    ldx #100
    jsr mul16
    ldx CR_N
    bne :+
    ldx #1
:   jsr div16
    cmp #41
    bcs :+
    lda #0
:   sta CR_M
    lda #I_GROUND
    ldx CR_I
    ldy #NONE
    jsr push_issue
@edge:
    lda CR_I
    OBJOFF
    lda a:OBJS+O_FLAGS,x
    and #F_PROP|F_TC
    cmp #F_PROP
    beq @nextobj
    lda a:OBJS+O_X,x
    bmi @off
    lda a:OBJS+O_W,x
    and #$00ff
    clc
    adc a:OBJS+O_X,x
    sec
    sbc #257
    BGES @off
    lda a:OBJS+O_Y,x
    bmi @off
    lda a:OBJS+O_H,x
    and #$00ff
    clc
    adc a:OBJS+O_Y,x
    sec
    sbc #161
    BGES @off
    bra @nextobj
@off:
    lda #60
    sta CR_M
    lda #I_EDGE
    ldx CR_I
    ldy #NONE
    jsr push_issue
@nextobj:
    inc CR_I
    jmp @obj
@pairs:
    stz CR_I
@pi:
    lda CR_I
    inc a
    sta CR_J
@pj:
    lda NOBJ
    and #$00ff
    cmp CR_J
    beq @nexti
    bcs :+
    jmp @rels
:   jsr pair
    inc CR_J
    bra @pj
@nexti:
    inc CR_I
    lda NOBJ
    and #$00ff
    cmp CR_I
    beq @rels
    bcs @pi
@rels:
    stz CR_I
@rel:
    lda NRELS
    cmp CR_I
    bne :+
    jmp @srels
:   jsr rel_ok
    bcc :+
    lda #100
    sta CR_M
    lda CR_I
    asl a
    asl a
    tax
    lda a:RELS,x
    and #$00ff
    tax
    lda #I_RELATION
    ldy #NONE
    jsr push_issue
:   inc CR_I
    bra @rel
@srels:
    stz CR_I
@srel:
    lda NSRELS
    cmp CR_I
    beq @seams
    lda CR_I
    asl a
    tax
    lda a:SRELS,x
    and #$00ff
    pha
    jsr near_water
    pla
    bcs :+
    tax
    lda #100
    sta CR_M
    lda #I_RELATION
    ldy #NONE
    jsr push_issue
:   inc CR_I
    bra @srel
@seams:
    jsr seams
    asl a
    asl a
    asl a
    cmp #81
    bcc :+
    lda #80
:   sta CR_M
    lda #I_SEAM
    ldx #$ff
    ldy CR_FIRST
    jsr push_issue
    jsr runs
    sta CR_N
    asl a
    clc
    adc CR_N
    asl a
    asl a
    cmp #51
    bcc :+
    lda #50
:   sta CR_M
    lda #I_REPEAT
    ldx #$ff
    ldy CR_FIRST
    jsr push_issue
    jsr balance
    ; Sum and score.
    stz CR_SUM
    ldx #0
    ldy ISSUE_N
@sum:
    cpy #0
    beq @score
    lda a:ISSUES+4,x
    and #$00ff
    clc
    adc CR_SUM
    sta CR_SUM
    txa
    clc
    adc #8
    tax
    dey
    bra @sum
@score:
    lda CR_SUM
    lsr a
    lsr a
    sta CR_SUM
    lda #100
    sec
    sbc CR_SUM
    bpl :+
    lda #0
:   rts
.endproc

horizon_rows: .word 76, 108, 60


; Overlap test for the pair CR_I < CR_J.
.proc pair
    .a16
    .i16
    lda CR_I
    OBJOFF
    stx CR_OI
    lda CR_J
    OBJOFF
    stx CR_OJ
    ldy CR_OI
    lda a:OBJS+O_GROUND,y
    and #$00ff
    cmp #G_WALL
    bne :+
    rts
:   lda a:OBJS+O_GROUND,x
    and #$00ff
    cmp #G_WALL
    bne :+
    rts
:   lda CR_I
    ldx CR_J
    jsr related
    bcc :+
    rts
:   ldx CR_OI
    ldy CR_OJ
    lda a:OBJS+O_FLAGS,x
    and #F_PROP|F_BG
    cmp #F_PROP|F_BG
    php
    lda a:OBJS+O_FLAGS,y
    and #F_PROP|F_BG
    cmp #F_PROP|F_BG
    beq @pb
    plp
    beq @differ
    bra @measure
@pb:
    plp
    beq @measure
@differ:
    lda a:OBJS+O_FLAGS,x
    ora a:OBJS+O_FLAGS,y
    and #F_BG
    beq @measure
    lda a:OBJS+O_FLAGS,x
    and #F_TC
    bne @measure
    lda a:OBJS+O_FLAGS,y
    and #F_TC
    bne @measure
    rts
@measure:
    lda CR_I
    ldx CR_J
    jsr obj_overlap
    sta CR_N
    ; m = min(area a, area b)
    ldx CR_OI
    lda a:OBJS+O_W,x
    and #$00ff
    pha
    lda a:OBJS+O_H,x
    and #$00ff
    plx
    jsr mul16
    sta CR_M
    ldx CR_OJ
    lda a:OBJS+O_W,x
    and #$00ff
    pha
    lda a:OBJS+O_H,x
    and #$00ff
    plx
    jsr mul16
    cmp CR_M
    bcs :+
    sta CR_M
:   lda CR_M
    bne :+
    inc CR_M
:   lda CR_N
    ldx #100
    jsr mul16
    ldx CR_M
    jsr div32
    cmp #4
    bcs :+
    rts
:   cmp #101
    bcc :+
    lda #100
:   sta CR_M
    asl a
    asl a
    asl a
    clc
    adc CR_M                   ; 9 * r
    ldx #10
    jsr div16
    sta CR_M
    lda #I_OVERLAP
    ldx CR_J
    ldy #NONE
    jmp push_issue
.endproc

; Carry set when relation CR_I does not hold.
.proc rel_ok
    .a16
    .i16
    lda CR_I
    asl a
    asl a
    tax
    lda a:RELS+1,x
    and #$00ff
    sta CR_R
    lda a:RELS+2,x
    and #$00ff
    asl a
    asl a
    asl a
    asl a
    sta CR_OJ
    lda a:RELS,x
    and #$00ff
    asl a
    asl a
    asl a
    asl a
    sta CR_OI
    lda CR_R
    cmp #R_ON
    beq @on
    cmp #R_IN
    bne :+
    jmp @in
:   cmp #R_BY
    bne :+
    jmp @by
:   ; under: ob.foot < oa.y
    ldx CR_OJ
    jsr obj_foot
    ldx CR_OI
    sec
    sbc a:OBJS+O_Y,x
    BLTS @ok
    bra @bad
@on:
    ldx CR_OI
    jsr obj_cx
    sta CR_X
    ldx CR_OJ
    sec
    sbc a:OBJS+O_X,x
    ldx #0
    jsr smax
    pha
    ldx CR_OJ
    lda a:OBJS+O_W,x
    and #$00ff
    dec a
    tax
    pla
    jsr smin
    ldx CR_OJ
    jsr top_of
    clc
    adc a:OBJS+O_Y,x
    dec a
    sta CR_F                   ; top - 1
    ldx CR_OI
    jsr obj_foot
    sec
    sbc CR_F
    jsr abs16
    cmp #3
    bcs @bad
    ldx CR_OJ
    lda CR_X
    sec
    sbc a:OBJS+O_X,x
    beq @bad
    BLTS @bad
    lda a:OBJS+O_W,x
    and #$00ff
    clc
    adc a:OBJS+O_X,x
    sec
    sbc CR_X
    beq @bad
    BLTS @bad
@ok:
    clc
    rts
@bad:
    sec
    rts
@in:
    ldx CR_OI
    ldy CR_OJ
    lda a:OBJS+O_X,x
    sec
    sbc a:OBJS+O_X,y
    BLTS @bad
    lda a:OBJS+O_W,y
    and #$00ff
    clc
    adc a:OBJS+O_X,y
    sta CR_F
    lda a:OBJS+O_W,x
    and #$00ff
    clc
    adc a:OBJS+O_X,x
    sec
    sbc CR_F
    beq :+
    BGES @bad
:   ldx CR_OI
    ldy CR_OJ
    lda a:OBJS+O_Y,x
    sec
    sbc a:OBJS+O_Y,y
    BLTS @bad
    ldx CR_OJ
    jsr obj_foot
    sta CR_F
    ldx CR_OI
    jsr obj_foot
    sec
    sbc CR_F
    beq @ok
    BLTS @ok
    bra @bad
@by:
    ldx CR_OI
    ldy CR_OJ
    lda a:OBJS+O_W,y
    and #$00ff
    clc
    adc a:OBJS+O_X,y
    eor #$ffff
    sec
    adc a:OBJS+O_X,x
    pha                        ; oa.x - (ob.x + ob.w)
    lda a:OBJS+O_W,x
    and #$00ff
    clc
    adc a:OBJS+O_X,x
    eor #$ffff
    sec
    adc a:OBJS+O_X,y           ; ob.x - (oa.x + oa.w)
    plx
    jsr smax
    sec
    sbc #33
    JGES @bad
    ldx CR_OJ
    jsr obj_foot
    sta CR_F
    ldx CR_OI
    jsr obj_foot
    sec
    sbc CR_F
    jsr abs16
    cmp #21
    bcc *+5
    jmp @bad
    clc
    rts
.endproc

; Count edge mismatches in both layers. A = count, CR_FIRST = first cell.
.proc seams
    .a16
    .i16
    stz CR_N
    lda #NONE
    sta CR_FIRST
    stz CR_L
@layer:
    lda CR_L
    asl a
    asl a
    tax
    lda P_META0,x
    sta PX
    lda P_META0+2,x
    sta PX+2
    stz CR_C
@cell:
    lda CR_C
    jsr layer_meta
    sta CR_X
    ; east
    lda CR_C
    and #15
    cmp #15
    beq @south
    lda CR_C
    inc a
    jsr layer_meta
    ldx #9                     ; this east socket
    ldy #11                    ; neighbour west socket
    jsr sock_pair
@south:
    lda CR_C
    cmp #144
    bcs @next
    adc #16
    jsr layer_meta
    ldx #10
    ldy #8
    jsr sock_pair
@next:
    inc CR_C
    lda CR_C
    cmp #160
    bne @cell
    inc CR_L
    lda CR_L
    cmp #2
    bne @layer
    lda CR_N
    rts
.endproc

; Grid value of cell A in layer CR_L, NONE read as 0.
.proc layer_meta
    .a16
    .i16
    asl a
    ldx CR_L
    beq :+
    clc
    adc #320
:   tax
    lda a:G0,x
    cmp #NONE
    bne :+
    lda #0
:   rts
.endproc

; Compare socket X of meta CR_X with socket Y of meta A; count a mismatch.
.proc sock_pair
    .a16
    .i16
    asl a
    asl a
    asl a
    asl a
    asl a
    sta CR_M
    tya
    clc
    adc CR_M
    tay
    lda [PX],y
    and #$00ff
    sta CR_M
    lda CR_X
    asl a
    asl a
    asl a
    asl a
    asl a
    sta CR_F
    txa
    clc
    adc CR_F
    tay
    lda [PX],y
    and #$00ff
    cmp CR_M
    beq @done
    inc CR_N
    lda CR_FIRST
    cmp #NONE
    bne @done
    lda CR_L
    xba
    ora CR_C
    sta CR_FIRST
@done:
    rts
.endproc

; Runs of six equal non-uniform metas in a row. A = count, CR_FIRST set.
.proc runs
    .a16
    .i16
    stz CR_N
    lda #NONE
    sta CR_FIRST
    stz CR_L
@layer:
    lda CR_L
    asl a
    asl a
    tax
    lda P_META0,x
    sta PX
    lda P_META0+2,x
    sta PX+2
    stz CR_C                   ; row start
@row:
    lda #1
    sta CR_RUN
    lda #1
    sta CR_X                   ; column
@col:
    lda CR_C
    clc
    adc CR_X
    asl a
    ldx CR_L
    beq :+
    clc
    adc #320
:   tax
    lda a:G0,x
    cmp a:G0-2,x
    bne @reset
    cmp #NONE
    beq @reset
    asl a
    asl a
    asl a
    asl a
    asl a
    adc #13
    tay
    lda [PX],y
    and #1
    bne @reset
    inc CR_RUN
    lda CR_RUN
    cmp #6
    bne @nextcol
    inc CR_N
    lda CR_FIRST
    cmp #NONE
    bne @nextcol
    lda CR_C
    clc
    adc CR_X
    dec a
    sta CR_FIRST
    lda CR_L
    xba
    ora CR_FIRST
    sta CR_FIRST
    bra @nextcol
@reset:
    lda #1
    sta CR_RUN
@nextcol:
    inc CR_X
    lda CR_X
    cmp #16
    bne @col
    lda CR_C
    clc
    adc #16
    sta CR_C
    cmp #160
    bne @row
    inc CR_L
    lda CR_L
    cmp #2
    beq *+5
    jmp @layer
    lda CR_N
    rts
.endproc

; Opaque weight (quarter pixels) of the variant at SUBJ offset A.
.proc opaque_of
    .a16
    .i16
    inc a
    inc a
    tay
    lda [P_SUBJ],y
    rts
.endproc

; Left and right weight; balance penalty.
.proc balance
    .a16
    .i16
    lda #1
    sta CR_L
    sta CR_R
    stz CR_I
@obj:
    lda NOBJ
    and #$00ff
    cmp CR_I
    beq @dets
    lda CR_I
    OBJOFF
    lda a:OBJS+O_FLAGS,x
    and #F_PROP|F_BG
    cmp #F_PROP|F_BG
    beq @nexto
    jsr obj_cx
    pha
    lda a:OBJS+O_VOFF,x
    jsr opaque_of
    plx
    jsr add_side_signed
@nexto:
    inc CR_I
    bra @obj
@dets:
    stz CR_I
@det:
    lda NDET
    and #$00ff
    cmp CR_I
    beq @imb
    lda CR_I
    asl a
    asl a
    asl a
    tax
    lda a:DETS+D_VOFF,x
    tay
    lda [P_SUBJ],y
    and #$00ff
    lsr a
    clc
    adc a:DETS+D_X,x
    pha
    lda a:DETS+D_VOFF,x
    jsr opaque_of
    plx
    jsr add_side_signed
    inc CR_I
    bra @det
@imb:
    lda CR_L
    sec
    sbc CR_R
    jsr abs16
    ldx #100
    jsr mul16
    lda CR_L
    clc
    adc CR_R
    bne :+
    lda #1
:   tax
    jsr div32
    cmp #76
    bcs :+
    lda #0
    bra @push
:   sec
    sbc #75
    sta CR_M
    asl a
    clc
    adc CR_M
    asl a
    asl a                      ; 12 * excess
    ldx #10
    jsr div16
@push:
    sta CR_M
    lda #I_BALANCE
    ldx #$ff
    ldy #NONE
    jmp push_issue
.endproc

; Add weight A to the left when the signed centre X is below 128.
.proc add_side_signed
    .a16
    .i16
    pha
    txa
    sec
    sbc #128
    BLTS @left
    pla
    clc
    adc CR_R
    sta CR_R
    rts
@left:
    pla
    clc
    adc CR_L
    sta CR_L
    rts
.endproc

; ---------------------------------------------------------------- revise
; Issue at ISSUES + X. Sets LAST_ACT, LAST_P1 and LAST_P2 for the screen.
.proc revise
    .a16
    .i16
    lda a:ISSUES,x
    and #$00ff
    sta LAST_KIND
    lda a:ISSUES+1,x
    and #$00ff
    sta LAST_OBJ
    lda a:ISSUES+2,x
    sta RV_N                   ; cell
    sta LAST_CELL
    lda LAST_KIND
    cmp #I_THIRDS
    bne :+
    jmp rv_thirds
:   cmp #I_HORIZON
    bne :+
    jmp rv_horizon
:   cmp #I_RELATION
    bne :+
    jmp rv_relation
:   cmp #I_SEAM
    bne :+
    jmp rv_resolve
:   cmp #I_REPEAT
    bne :+
    jmp rv_resolve
:   cmp #I_BALANCE
    bne :+
    jmp rv_balance
:   jmp rv_move
.endproc

.proc rv_thirds
    .a16
    .i16
    lda PRIMARY
    jsr root_of
    sta RV_ROOT
    lda PRIMARY
    OBJOFF
    jsr obj_cx
    sta RV_PC
    lda RV_ROOT
    OBJOFF
    lda a:OBJS+O_X,x
    sta RV_RX
    lda #$ffff
    sta RV_BEST
    stz RV_T
@t:
    lda #0
    sta RV_DX
@dx:
    lda RV_T
    asl a
    tax
    lda f:third_lines,x
    clc
    adc RV_RX
    sec
    sbc RV_PC
    sta RV_X
    lda RV_DX
    asl a
    tax
    lda f:third_steps,x
    clc
    adc RV_X
    tax
    lda RV_ROOT
    jsr move_group
    bcs @restore
    jsr inside
    bcs @restore
    jsr critic
    sta RV_N
    lda RV_BEST
    cmp #$ffff
    beq @better
    lda RV_N
    cmp RV_BEST
    beq @restore
    bcc @restore
@better:
    lda RV_N
    sta RV_BEST
    lda RV_T
    sta RV_BI
    jsr save_b
@restore:
    jsr restore_a
    inc RV_DX
    lda RV_DX
    cmp #5
    bne @dx
    inc RV_T
    lda RV_T
    cmp #2
    bne @t
    lda RV_BEST
    cmp #$ffff
    bne :+
    lda #2                     ; no third fits
    sta LAST_ACT
    rts
:   jsr restore_b
    lda #1
    sta LAST_ACT
    lda RV_BI
    sta LAST_P1
    rts
.endproc

third_lines: .word 85, 171
third_steps: .word $fff0, $fff8, 0, 8, 16

; Carry clear when every object stands inside the field or is a wall or
; sky object.
.proc inside
    .a16
    .i16
    ldx #0
@loop:
    lda NOBJ
    and #$00ff
    asl a
    asl a
    asl a
    asl a
    sta MT
    cpx MT
    bcs @yes
    lda a:OBJS+O_GROUND,x
    and #$00ff
    cmp #G_WALL
    beq @next
    cmp #G_SKY
    beq @next
    lda a:OBJS+O_X,x
    bmi @no
    lda a:OBJS+O_W,x
    and #$00ff
    clc
    adc a:OBJS+O_X,x
    sec
    sbc #257
    BGES @no
@next:
    txa
    clc
    adc #16
    tax
    bra @loop
@yes:
    clc
    rts
@no:
    sec
    rts
.endproc

.proc rv_horizon
    .a16
    .i16
    stz RV_SKY
    lda LAND
    sta RV_LAND
    ldx #0
@scan:
    lda NOBJ
    and #$00ff
    asl a
    asl a
    asl a
    asl a
    sta MT
    cpx MT
    bcs @order
    lda a:OBJS+O_GROUND,x
    and #$00ff
    cmp #G_LAND
    bne :+
    lda #1
    sta RV_LAND
    lda #G_LAND
:   cmp #G_SKY
    beq :+
    cmp #G_LAND
    bne @next
:   lda a:OBJS+O_FLAGS,x
    and #F_PROP
    bne @next
    lda a:OBJS+O_H,x
    and #$00ff
    cmp #31
    bcc @next
    lda #1
    sta RV_SKY
@next:
    txa
    lsr a
    lsr a
    lsr a
    tay
    lda a:OBJS+O_X,x
    sta RV_XS,y
    txa
    clc
    adc #16
    tax
    bra @scan
@order:
    lda #$ffff
    sta RV_BEST
    stz RV_T
@try:
    ; Rows to try: skyish scenes try the low horizon first.
    lda RV_SKY
    eor RV_T
    and #1
    beq :+
    lda #1
    bra :++
:   lda #2
:   sta RV_HI
    asl a
    ora RV_LAND
    sep #$20
    .a8
    sta BLOCKOUT
    rep #$20
    .a16
    lda #0
    jsr fill
    lda #1
    jsr fill
    jsr clear_dets
    stz RV_I
@obj:
    lda NOBJ
    and #$00ff
    cmp RV_I
    beq @scatter
    lda RV_I
    jsr is_dependent
    bcs @nexto
    lda RV_I
    OBJOFF
    lda a:OBJS+O_GROUND,x
    and #$00ff
    cmp #G_SKY
    bne :+
    lda #12
    sta a:OBJS+O_Y,x
:   lda RV_I
    asl a
    tax
    lda RV_XS,x
    tax
    lda RV_I
    jsr move_group
    bcc @nexto
    jsr place_all
@nexto:
    inc RV_I
    bra @obj
@scatter:
    lda #0
    ldx #0
    jsr scatter
    jsr critic
    sta RV_N
    lda RV_BEST
    cmp #$ffff
    beq @better
    lda RV_N
    cmp RV_BEST
    beq @restore
    bcc @restore
@better:
    lda RV_N
    sta RV_BEST
    lda RV_HI
    sta RV_BI
    jsr save_b
@restore:
    jsr restore_a
    inc RV_T
    lda RV_T
    cmp #2
    beq :+
    jmp @try
:   jsr restore_b
    lda #3
    sta LAST_ACT
    lda RV_BI
    sta LAST_P1
    rts
.endproc

; Empty the detail list.
.proc clear_dets
    .a16
    .i16
    ldx #0
@loop:
    stz a:DETS,x
    inx
    inx
    cpx #64
    bne @loop
    sep #$20
    .a8
    stz NDET
    rep #$20
    .a16
    rts
.endproc

.proc rv_move
    .a16
    .i16
    lda LAST_OBJ
    sta RV_I
    jsr is_dependent
    bcc :+
    lda RV_I
    jsr root_of
    sta RV_I
:   lda RV_I
    OBJOFF
    lda a:OBJS+O_W,x
    and #$00ff
    sta RV_W
    eor #$ffff
    sec
    adc #252
    pha
    lda a:OBJS+O_X,x
    ldx #4
    jsr smax
    plx
    jsr smin
    sta RV_X0
    stz RV_DX
@scan:
    lda RV_DX
    cmp #240
    bcs @none
    lda RV_X0
    clc
    adc RV_DX
    jsr @one
    bcc @found
    lda RV_X0
    sec
    sbc RV_DX
    jsr @one
    bcc @found
    lda RV_DX
    clc
    adc #8
    sta RV_DX
    bra @scan
@none:
    lda #5
    sta LAST_ACT
    rts
@found:
    lda #4
    sta LAST_ACT
    lda RV_I
    OBJOFF
    lda a:OBJS+O_KEY,x
    and #$00ff
    sta LAST_P1
    lda RV_X
    sta LAST_P2
    rts
@one:
    sta RV_X
    sec
    sbc #2
    BLTS @skip
    lda RV_X
    clc
    adc RV_W
    sec
    sbc #255
    BGES @skip
    ldx RV_X
    lda RV_I
    jsr move_group
    bcs @back
    jsr clash
    bcc @ok
@back:
    jsr restore_a
@skip:
    sec
    rts
@ok:
    clc
    rts
.endproc

; Carry set when object RV_I overlaps an unrelated object it may not cover.
.proc clash
    .a16
    .i16
    stz RV_J
@loop:
    lda NOBJ
    and #$00ff
    cmp RV_J
    beq @no
    lda RV_J
    cmp RV_I
    beq @next
    OBJOFF
    lda a:OBJS+O_FLAGS,x
    and #F_BG
    beq :+
    lda a:OBJS+O_GROUND,x
    and #$00ff
    cmp #G_WALL
    beq @next
:   lda a:OBJS+O_FLAGS,x
    and #F_PROP|F_TC
    cmp #F_PROP
    beq @next
    lda RV_I
    ldx RV_J
    jsr related
    bcs @next
    lda RV_I
    ldx RV_J
    jsr obj_overlap
    cmp #0
    bne @yes
@next:
    inc RV_J
    bra @loop
@no:
    clc
    rts
@yes:
    sec
    rts
.endproc

.proc rv_relation
    .a16
    .i16
    ldx #0
@rel:
    lda NRELS
    asl a
    asl a
    sta MT
    cpx MT
    bcs @srel
    lda a:RELS,x
    and #$00ff
    cmp LAST_OBJ
    beq @apply
    inx
    inx
    inx
    inx
    bra @rel
@apply:
    sta AR_A
    lda a:RELS+1,x
    and #$00ff
    sta AR_R
    lda a:RELS+2,x
    and #$00ff
    sta AR_B
    jsr apply_rel
    bra @done
@srel:
    ldx #0
@s:
    lda NSRELS
    asl a
    sta MT
    cpx MT
    bcs @done
    lda a:SRELS,x
    and #$00ff
    cmp LAST_OBJ
    beq @sapply
    inx
    inx
    bra @s
@sapply:
    lda a:SRELS+1,x
    and #$00ff
    tax
    lda LAST_OBJ
    jsr apply_srel
    lda LAST_OBJ
    jsr place_dependents
@done:
    lda #6
    sta LAST_ACT
    lda LAST_OBJ
    OBJOFF
    lda a:OBJS+O_KEY,x
    and #$00ff
    sta LAST_P1
    rts
.endproc

.proc rv_resolve
    .a16
    .i16
    lda RV_N
    xba
    and #$00ff
    sta RV_HI                  ; layer
    lda RV_N
    and #$00ff
    sta RV_I                   ; cell
    stz REGLEN
    lda LAST_KIND
    cmp #I_REPEAT
    bne @square
    lda RV_I
    jsr add_cell
    lda RV_I
    dec a
    jsr add_cell
    lda RV_I
    inc a
    jsr add_cell
    bra @solve
@square:
    lda #$ffff
    sta RV_T                   ; dy
@dy:
    lda #$ffff
    sta RV_DX
@dx:
    lda RV_I
    and #15
    clc
    adc RV_DX
    cmp #16
    bcs @skip
    sta RV_X
    lda RV_I
    lsr a
    lsr a
    lsr a
    lsr a
    clc
    adc RV_T
    cmp #10
    bcs @skip
    asl a
    asl a
    asl a
    asl a
    ora RV_X
    jsr add_cell
@skip:
    inc RV_DX
    lda RV_DX
    cmp #2
    bne @dx
    inc RV_T
    lda RV_T
    cmp #2
    bne @dy
@solve:
    lda RV_HI
    jsr set_layer
    lda TRIED_TOTAL
    ldx #7919
    jsr mul16
    clc
    adc SEED
    sta SSEED
    jsr solve
    jsr refresh_mats
    lda #7
    sta LAST_ACT
    lda REGLEN
    sta LAST_P1
    lda RV_HI
    sta LAST_P2
    rts
.endproc

; Append cell A to the region when it lies on the grid.
.proc add_cell
    .a16
    .i16
    cmp #160
    bcs @done
    ldx REGLEN
    sep #$20
    .a8
    sta a:REGION,x
    rep #$20
    .a16
    inc REGLEN
@done:
    rts
.endproc

.proc rv_balance
    .a16
    .i16
    stz CR_L
    stz CR_R
    stz CR_I
@obj:
    lda NOBJ
    and #$00ff
    cmp CR_I
    beq @side
    lda CR_I
    OBJOFF
    jsr obj_cx
    pha
    lda a:OBJS+O_VOFF,x
    jsr opaque_of
    plx
    jsr add_side_signed
    inc CR_I
    bra @obj
@side:
    lda CR_L
    cmp CR_R
    lda #0
    rol a
    eor #1                     ; 1 when l < r: add on the left
    sta LAST_P2
    beq :+
    lda #1
    bra :++
:   lda #2
:   ldx #2
    jsr scatter
    sta LAST_P1
    lda #8
    sta LAST_ACT
    rts
.endproc
