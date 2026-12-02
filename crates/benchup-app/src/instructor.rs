//! Live SketchUp-style Instructor panel documenting the currently active tool (English / 简体中文).
use super::*;
use crate::inspector_table::{Column, InspectorTable};
use benchup_core::{Tool, i18n::Locale};

struct ToolGuide {
    steps: &'static [&'static str],
    modifiers: Vec<(&'static str, &'static str)>,
    measurements: Option<&'static str>,
}

fn tool_guide(tool: Tool, mac: bool, zh: bool) -> ToolGuide {
    let copy_key = if mac { "Option" } else { "Ctrl" };
    let orbit_key = if mac { "Cmd + move" } else { "Ctrl + move" };
    let orbit_key_zh = if mac { "Cmd + 移动" } else { "Ctrl + 移动" };
    if zh {
        return match tool {
            Tool::Sphere | Tool::Cylinder | Tool::Prism | Tool::Frustum | Tool::NurbsSurface => ToolGuide {
            steps: match tool {
                Tool::NurbsSurface => &["点击两个对角点定义曲面范围。", "拖动控制点，或在参数面板调整坐标和权重。"],
                Tool::Sphere => &["点击底部定位点，再点击确定半径。"],
                _ => &["点击底面中心，再点击确定半径。", "移动鼠标设置高度，点击完成。"],
            },
            modifiers: vec![],
            measurements: Some(match tool {
                Tool::Sphere => "0.5m",
                Tool::Frustum => "0.5m, 0.25m, 1m",
                _ => "1m, 2m",
            }),
        },
        Tool::Select => ToolGuide {
                steps: &[
                    "点击边线、面、群组或组件即可选中。",
                    "按住拖动框选多个图元（左向右为窗口包含，右向左可跨界选）。",
                    "双击面可选中边界，双击边可选中相邻面。三击可选中所有相连几何体。",
                    "双击群组或组件可进入其内部编辑层级。",
                ],
                modifiers: vec![
                    (copy_key,"添加到选区"),
                    (if mac {"Shift + Option"} else {"Shift + Ctrl"},"从选区移除"),
                    ("Shift", "切换选中状态"),
                    ("Esc", "关闭当前编辑中的群组或组件"),
                    ("右键菜单", "打开图元操作与创建群组/组件菜单"),
                ],
                measurements: None,
            },
            Tool::Line => ToolGuide {
                steps: &[
                    "点击放置线段的起点。",
                    "沿红（X）、绿（Y）或蓝（Z）轴推理方向移动鼠标。",
                    "点击完成当前线段，并可继续连续画线形成闭合面。",
                ],
                modifiers: vec![
                    ("→ / ← / ↑", "锁定推理方向为 X（红）/ Y（绿）/ Z（蓝）"),
                    ("↓", "清除当前轴向锁定"),
                    (orbit_key_zh, "绘制过程中临时环绕旋转视角"),
                    ("Esc", "结束当前连续画线"),
                ],
                measurements: Some("5m, 60cm - 89mm, (1m + 20cm) / 2"),
            },
            Tool::Rectangle => ToolGuide {
                steps: &[
                    "点击确定矩形的第一个角点。",
                    "沿对角方向移动光标设定尺寸。",
                    "点击对角点或输入 宽,高 生成填充面。",
                ],
                modifiers: vec![
                    ("→ / ← / ↑", "锁定绘图平面法线方向（X / Y / Z）"),
                    ("↓", "解除平面锁定恢复自动对齐"),
                    (orbit_key_zh, "绘制过程中临时环绕视角"),
                ],
                measurements: Some("宽, 高: 2.4m, 60cm  或  5m,50mm"),
            },
            Tool::Circle => ToolGuide {
                steps: &[
                    "点击放置圆心。",
                    "向外移动鼠标预览圆半径。",
                    "点击或输入半径生成 48 段圆面。",
                ],
                modifiers: vec![
                    ("→ / ← / ↑", "锁定圆平面法线方向（X / Y / Z）"),
                    ("↓", "清除平面锁定"),
                    (orbit_key_zh, "绘制过程中临时环绕视角"),
                ],
                measurements: Some("半径: 25cm, 0.5m, 12in"),
            },
            Tool::Polygon => ToolGuide {
                steps: &[
                    "点击放置多边形中心。",
                    "向外移动设定外接圆半径与朝向。",
                    "点击生成多边形表面（右键图标可修改边数）。",
                ],
                modifiers: vec![
                    ("→ / ← / ↑", "锁定多边形平面法线方向"),
                    ("↓", "清除平面锁定"),
                    ("右键点击工具按钮", "修改多边形边数 (3–64)"),
                ],
                measurements: Some("半径: 30cm, 1.5m"),
            },
            Tool::Freehand => ToolGuide {
                steps: &[
                    "按住鼠标左键在地面或表面上自由绘制。",
                    "回到起点闭合轮廓即可自动填充成面。",
                    "松开鼠标完成手绘路径。",
                ],
                modifiers: vec![
                    ("→ / ← / ↑", "锁定手绘平面法线方向"),
                    (orbit_key_zh, "暂停笔划并环绕旋转视角"),
                    ("Esc", "取消当前手绘路径"),
                ],
                measurements: Some("路径总长度: 1.2m"),
            },
            Tool::Erase => ToolGuide {
                steps: &[
                    "点击边线、面、辅助线或对象即可擦除。",
                    "按住鼠标扫过多个图元可批量擦除。",
                ],
                modifiers: vec![
                    ("中键拖动", "无需切换工具即可临时环绕视角"),
                    ("Esc", "取消当前擦除轨迹"),
                ],
                measurements: None,
            },
            Tool::PushPull => ToolGuide {
                steps: &[
                    "点击表面并松开（移动再点击），或直接按住表面拖动推拉。",
                    "推拉完成后可直接输入精确数值 + 回车二次修改。",
                    "双击任意表面可立即重复上次推拉距离。",
                ],
                modifiers: vec![
                    ("Ctrl", "切换“新建起始面”（按组划分新体/台阶）"),
                    ("→ / ← / ↑", "锁定自定义挤出轴或对齐参考坐标"),
                    ("Esc", "取消推拉预览"),
                ],
                measurements: Some("距离: 18mm, 75cm, -20cm"),
            },
            Tool::Offset => ToolGuide {
                steps: &[
                    "点击并拖动（或点击表面后移动）即可 360° 自由向内/向外偏移。",
                    "靠近表面边距会自动约束到最大有效内缩范围，防止破面。",
                    "双击任意表面可立即重复上次偏移距离。",
                ],
                modifiers: vec![
                    ("→ / ← / ↑", "约束测量点到 X / Y / Z 轴向"),
                    ("↓", "清除轴/平面约束"),
                    ("Esc", "取消偏移预览"),
                ],
                measurements: Some("偏移量: 40mm, -2cm"),
            },
            Tool::Move => ToolGuide {
                steps: &[
                    "先选择几何体（或直接悬停拾取），点击移动基点。",
                    "利用红/绿/蓝轴向推理与捕捉点移动到目标位置。",
                    "点击确定位置；复制后输入 /3 或 3x 可创建等分/重复阵列。",
                ],
                modifiers: vec![
                    (copy_key, "切换 移动 / 复制 模式"),
                    ("/N 或 Nx", "复制放置后立即创建阵列 (/3 或 3x)"),
                    ("→ / ← / ↑", "锁定沿 X / Y / Z 轴移动"),
                ],
                measurements: Some("距离: 1.2m, 350mm · 阵列: /4 或 5x"),
            },
            Tool::Rotate => ToolGuide {
                steps: &[
                    "点击设定旋转轴心（枢轴点）。",
                    "点击第二点确立起始参考臂。",
                    "绕中心转动并点击完成旋转，或直接输入角度。",
                ],
                modifiers: vec![
                    ("→ / ← / ↑", "锁定旋转平面法线为 X / Y / Z"),
                    ("↓", "恢复自动表面法线对齐"),
                    ("Esc", "取消旋转"),
                ],
                measurements: Some("角度: 90, 45deg, 180 / 4"),
            },
            Tool::Scale => ToolGuide {
                steps: &[
                    "选中对象后将显示 26 个 3D 缩放控制柄。",
                    "点击角点、棱边、面中心或自定义参考点。",
                    "拖动改变大小或输入比例系数，点击确认。",
                ],
                modifiers: vec![
                    ("→ / ← / ↑", "单轴或双轴平面对齐约束"),
                    ("↓", "恢复等比缩放"),
                    ("Esc", "取消缩放预览"),
                ],
                measurements: Some("比例系数: 2, 0.5, 1.5"),
            },
            Tool::Paint => ToolGuide {
                steps: &[
                    "在样式/材质或右侧面板中选择颜色或自定义色值。",
                    "点击任意表面（或在群组模式下点击整个群组）上色。",
                ],
                modifiers: vec![
                    ("中键拖动", "涂色过程中随时环绕旋转观察模型"),
                    ("清除颜色", "将所选表面或群组还原为默认材质"),
                ],
                measurements: None,
            },
            Tool::TapeMeasure => ToolGuide {
                steps: &[
                    "点击起始边线、顶点或任意参考点。",
                    "移动鼠标可测量距离或预览青色平行辅助线。",
                    "点击第二点创建无限长/有限辅助参考线或辅助点。",
                ],
                modifiers: vec![
                    (if mac { "Cmd" } else { "Ctrl" }, "切换 创建辅助线 / 仅测量 模式"),
                    ("→ / ← / ↑", "锁定测量方向为 X / Y / Z"),
                    ("Esc", "清除当前测量"),
                ],
                measurements: Some("辅助线偏移: 50cm, 120mm"),
            },
            Tool::Protractor => ToolGuide {
                steps: &[
                    "点击放置量角器中心点。",
                    "点击基准边点确立 0° 基准线。",
                    "移动并点击（或直接输入角度）创建角度辅助线。",
                ],
                modifiers: vec![
                    (if mac { "Cmd" } else { "Ctrl" }, "切换 创建辅助线 / 仅测量 模式"),
                    ("→ / ← / ↑", "锁定测量平面法线方向"),
                ],
                measurements: Some("角度: 45, 22.5deg, 90 / 2"),
            },
            Tool::Dimensions => ToolGuide {
                steps: &[
                    "点击第一个端点或顶点。",
                    "点击第二个端点确立标注跨度。",
                    "向外拉出尺寸引线并点击放置标注文字。",
                ],
                modifiers: vec![
                    ("→ / ← / ↑", "将标注对齐为 X / Y / Z 轴向投影长度"),
                    ("↓", "恢复两点间真实 3D 空间距离"),
                ],
                measurements: None,
            },
            Tool::Text => ToolGuide {
                steps: &[
                    "点击边线、表面、群组或组件作为附着点。",
                    "点击放置文字标注框的位置。",
                    "输入标注文字后按回车保存。",
                ],
                modifiers: vec![
                    ("Shift + 回车", "在标注框内换行"),
                    ("双击标注文字", "重新编辑已有引线标注内容"),
                ],
                measurements: None,
            },
            Tool::Image => ToolGuide {
                steps: &[
                    "点击设置参考图像的第一个角点。",
                    "拖动或点击对角点决定贴图平面尺寸。",
                    "选择本地 PNG、JPEG 或 WebP 图片放入场景。",
                ],
                modifiers: vec![
                    ("→ / ← / ↑", "锁定贴图平面法线方向"),
                    ("↓", "取消平面锁定"),
                ],
                measurements: Some("宽, 高: 2m, 1.5m"),
            },
            Tool::Orbit => ToolGuide {
                steps: &[
                    "在视口内按住左键拖动即可环绕旋转相机。",
                    "滚动鼠标滚轮以指针为中心缩放视图。",
                ],
                modifiers: vec![
                    ("Shift + 拖动", "平滑平移视角"),
                    ("中键拖动", "在任意建模工具中临时环绕观察"),
                    ("Alt + ← / →", "在历史相机视角间后退或前进"),
                ],
                measurements: None,
            },
            Tool::Pan => ToolGuide {
                steps: &[
                    "在视口内拖动即可不改变角度地平移画面。",
                    "使用滚轮在保持当前角度的同时缩放。",
                ],
                modifiers: vec![
                    ("Shift + 中键拖动", "在任意工具中临时平移画面"),
                    ("Alt + ← / →", "返回上一相机或前进到下一相机视图"),
                ],
                measurements: None,
            },
            Tool::Zoom => ToolGuide {
                steps: &[
                    "按住鼠标向上拖动以拉近（放大）画面。",
                    "向下拖动以平滑拉远（缩小）画面。",
                ],
                modifiers: vec![
                    ("Shift + Z", "充满视口（自动居中适配整个模型）"),
                    ("Alt + ← / →", "查看历史相机视角"),
                ],
                measurements: None,
            },
            Tool::Flip => ToolGuide {
                steps: &[
                    "选中需要镜像翻转的几何体、群组或组件。",
                    "点击红 / 绿 / 蓝彩色对称平面完成镜像。",
                ],
                modifiers: vec![("→ / ← / ↑", "直接沿 X / Y / Z 轴执行镜像")],
                measurements: None,
            },
            Tool::OuterShell | Tool::Union | Tool::Intersect | Tool::Trim | Tool::Split => {
                ToolGuide {
                    steps: &[
                        "先选择或点击第一个封闭实体。",
                        "点击第二个实体（修剪工具中为目标实体）。",
                        "布尔运算结果会自动生成为独立可编辑群组。",
                    ],
                    modifiers: vec![("Esc", "取消第一个实体的选择")],
                    measurements: None,
                }
            }
            Tool::GrainDirection => ToolGuide {
                steps: &[
                    "点击板材边线、表面或零件以设置木纹走向。",
                    "在视口与切料方案中检查装配体的纹理方向。",
                ],
                modifiers: vec![
                    ("→ / ← / ↑", "锁定木纹方向为 X / Y / Z"),
                    ("Esc", "清除锚点或退出工具"),
                ],
                measurements: None,
            },
            Tool::Walk => ToolGuide {
                steps: &[
                    "点击地面以人眼高度站立到该表面。",
                    "使用 WASD 或方向键行走，移动鼠标环顾四周。",
                ],
                modifiers: vec![
                    ("Shift / Space / Alt", "下蹲、跳跃或坐下 / 起身"),
                    ("Esc", "退出漫游模式并恢复原视角"),
                ],
                measurements: None,
            },
        };
    }

    match tool {
        Tool::Sphere | Tool::Cylinder | Tool::Prism | Tool::Frustum | Tool::NurbsSurface => ToolGuide {
            steps: match tool {
                Tool::NurbsSurface => &["Click opposite corners to place the patch.", "Drag a control point or edit its coordinates and weight in the inspector."],
                Tool::Sphere => &["Click the base point, then click to set the radius."],
                _ => &["Click the base center and a point on its rim.", "Move to set the height and click to finish."],
            },
            modifiers: vec![],
            measurements: Some(match tool {
                Tool::Sphere => "0.5m",
                Tool::Frustum => "0.5m, 0.25m, 1m",
                _ => "1m, 2m",
            }),
        },
        Tool::Select => ToolGuide {
            steps: &[
                "Click an edge, face, group, or component to select it.",
                "Drag a selection box to enclose multiple entities.",
                "Double-click a face for its edges, or an edge for adjoining faces. Triple-click for all connected geometry.",
                "Double-click a group or component to edit inside it.",
            ],
            modifiers: vec![
                (copy_key,"Add to selection"),
                (if mac {"Shift + Option"} else {"Shift + Ctrl"},"Subtract from selection"),
                ("Shift", "Toggle selection"),
                ("Esc", "Close the active group or component"),
                ("Right-click", "Open entity actions and grouping menu"),
            ],
            measurements: None,
        },
        Tool::Line => ToolGuide {
            steps: &[
                "Click to place the start point of an edge.",
                "Move in the desired direction along X, Y, or Z.",
                "Click to finish the segment, or continue chaining edges.",
            ],
            modifiers: vec![
                ("→ / ← / ↑", "Lock inference to X (Red), Y (Green), or Z (Blue)"),
                ("↓", "Clear active axis lock"),
                (orbit_key, "Temporarily orbit while drawing"),
                ("Esc", "Stop the current edge chain"),
            ],
            measurements: Some("5m, 60cm - 89mm, (1m + 20cm) / 2"),
        },
        Tool::Rectangle => ToolGuide {
            steps: &[
                "Click to set the first corner of the rectangle.",
                "Move diagonally to size the shape on the active plane.",
                "Click the opposite corner to create a filled face.",
            ],
            modifiers: vec![
                ("→ / ← / ↑", "Lock the drawing plane perpendicular to X, Y, or Z"),
                ("↓", "Unlock drawing plane back to automatic"),
                (orbit_key, "Temporarily orbit while drawing"),
            ],
            measurements: Some("Width, Height: 2.4m, 60cm  or  5m,50mm"),
        },
        Tool::Circle => ToolGuide {
            steps: &[
                "Click to place the center point of the circle.",
                "Move outward to preview the radius.",
                "Click to create the 48-segment circle and face.",
            ],
            modifiers: vec![
                ("→ / ← / ↑", "Lock circle plane perpendicular to X, Y, or Z"),
                ("↓", "Clear plane lock"),
                (orbit_key, "Temporarily orbit while drawing"),
            ],
            measurements: Some("Radius: 25cm, 0.5m, 12in"),
        },
        Tool::Polygon => ToolGuide {
            steps: &[
                "Click to set the center point of the polygon.",
                "Move outward to define the radius and orientation.",
                "Click to create the polygon face (right-click tile to set sides).",
            ],
            modifiers: vec![
                ("→ / ← / ↑", "Lock polygon plane perpendicular to X, Y, or Z"),
                ("↓", "Clear plane lock"),
                ("Right-click tool", "Change polygon side count (3–64)"),
            ],
            measurements: Some("Radius: 30cm, 1.5m"),
        },
        Tool::Freehand => ToolGuide {
            steps: &[
                "Press and drag across a face or ground plane to sketch.",
                "Return to the start point to close and fill a face.",
                "Release the mouse button to finish the stroke.",
            ],
            modifiers: vec![
                ("→ / ← / ↑", "Lock sketching plane perpendicular to X, Y, or Z"),
                (orbit_key, "Pause stroke and orbit view"),
                ("Esc", "Cancel the active stroke"),
            ],
            measurements: Some("Total path length: 1.2m"),
        },
        Tool::Erase => ToolGuide {
            steps: &[
                "Click an edge, face, guide, or object to erase it.",
                "Drag across multiple edges or faces to sweep-erase.",
            ],
            modifiers: vec![
                ("Middle-drag", "Orbit without switching tools"),
                ("Esc", "Cancel an in-progress sweep"),
            ],
            measurements: None,
        },
        Tool::PushPull => ToolGuide {
            steps: &[
                "Click & release (or press-drag-release) any face to extrude it.",
                "Type an exact distance + Enter immediately after committing to adjust.",
                "Double-click any face to repeat the last extrusion distance.",
            ],
            modifiers: vec![
                ("Ctrl", "Toggle creating a new starting face"),
                ("→ / ← / ↑", "Lock pull direction or snap coordinate"),
                ("Esc", "Cancel the extrusion preview"),
            ],
            measurements: Some("Distance: 18mm, 75cm, -20cm"),
        },
        Tool::Offset => ToolGuide {
            steps: &[
                "Click or drag anywhere inside or near a face to offset in 360°.",
                "Dragging inward softly clamps at the valid boundary limit without losing preview.",
                "Double-click any face to repeat the last offset distance.",
            ],
            modifiers: vec![
                ("→ / ← / ↑", "Constrain measurement point to X, Y, or Z"),
                ("↓", "Clear axis/plane constraint"),
                ("Esc", "Cancel offset preview"),
            ],
            measurements: Some("Offset: 40mm, -2cm"),
        },
        Tool::Move => ToolGuide {
            steps: &[
                "Select geometry (or hover an entity) and click a base point.",
                "Move to the destination using colored axis and point inferences.",
                "Click to place the selection at the target point.",
            ],
            modifiers: vec![
                (copy_key, "Toggle Move vs. Copy mode"),
                ("/N or Nx", "After placing a copy, create an array (/3 or 3x)"),
                ("→ / ← / ↑", "Lock movement along X, Y, or Z"),
            ],
            measurements: Some("Distance: 1.2m, 350mm · Array: /4 or 5x"),
        },
        Tool::Rotate => ToolGuide {
            steps: &[
                "Click to set the rotation center (pivot).",
                "Click a second point to set the starting reference arm.",
                "Sweep around the pivot and click to finish the rotation.",
            ],
            modifiers: vec![
                ("→ / ← / ↑", "Lock rotation plane perpendicular to X, Y, or Z"),
                ("↓", "Restore automatic plane inference"),
                ("Esc", "Cancel rotation"),
            ],
            measurements: Some("Angle: 90, 45deg, 180 / 4"),
        },
        Tool::Scale => ToolGuide {
            steps: &[
                "Select entities to reveal the 3D scale handles.",
                "Click a corner, edge, or face grip (or custom reference point).",
                "Drag to resize and click to apply.",
            ],
            modifiers: vec![
                ("→ / ← / ↑", "Lock one axis or combine two locks for a plane"),
                ("↓", "Restore uniform scaling"),
                ("Esc", "Cancel scaling preview"),
            ],
            measurements: Some("Scale factor: 2, 0.5, 1.5"),
        },
        Tool::Paint => ToolGuide {
            steps: &[
                "Pick a color swatch or custom color in Properties / Entity Info or Paint menu.",
                "Click any face (or group in Group paint mode) to apply color.",
            ],
            modifiers: vec![
                ("Middle-drag", "Orbit around the model while painting"),
                ("Clear Color", "Reset selected faces or groups back to default"),
            ],
            measurements: None,
        },
        Tool::TapeMeasure => ToolGuide {
            steps: &[
                "Click a starting edge, vertex, or point.",
                "Move across the model to measure distance or preview a cyan guide.",
                "Click a second point to create an infinite construction guide.",
            ],
            modifiers: vec![
                (if mac { "Cmd" } else { "Ctrl" }, "Toggle Create Guides vs. Measure Only"),
                ("→ / ← / ↑", "Lock measurement direction to X, Y, or Z"),
                ("Esc", "Clear current measurement"),
            ],
            measurements: Some("Guide offset: 50cm, 120mm"),
        },
        Tool::Protractor => ToolGuide {
            steps: &[
                "Click to place the protractor center.",
                "Click a baseline point to establish the 0° ray.",
                "Move and click (or type an angle) to create an angled guide.",
            ],
            modifiers: vec![
                (if mac { "Cmd" } else { "Ctrl" }, "Toggle Create Guides vs. Measure Only"),
                ("→ / ← / ↑", "Lock protractor plane perpendicular to X, Y, or Z"),
            ],
            measurements: Some("Angle: 45, 22.5deg, 90 / 2"),
        },
        Tool::Dimensions => ToolGuide {
            steps: &[
                "Click the first endpoint or edge vertex.",
                "Click the second endpoint to span the dimension.",
                "Move outward and click to place the dimension line.",
            ],
            modifiers: vec![
                ("→ / ← / ↑", "Align measured dimension along X, Y, or Z"),
                ("↓", "Return to true 3D aligned distance"),
            ],
            measurements: None,
        },
        Tool::Text => ToolGuide {
            steps: &[
                "Click any edge, face, group, or component anchor.",
                "Click where the leader text label should sit.",
                "Type label text and press Enter to save.",
            ],
            modifiers: vec![
                ("Shift + Enter", "Insert a new line inside the label"),
                ("Double-click label", "Edit existing leader text"),
            ],
            measurements: None,
        },
        Tool::Image => ToolGuide {
            steps: &[
                "Click to set the first corner of the reference image plane.",
                "Drag or click the opposite corner to size the image.",
                "Select a PNG, JPEG, or WebP file to place it in 3D.",
            ],
            modifiers: vec![
                ("→ / ← / ↑", "Lock placement plane perpendicular to X, Y, or Z"),
                ("↓", "Unlock drawing plane"),
            ],
            measurements: Some("Width, Height: 2m, 1.5m"),
        },
        Tool::Orbit => ToolGuide {
            steps: &[
                "Drag anywhere in the viewport to rotate the camera around the model.",
                "Scroll the mouse wheel to zoom toward the cursor.",
            ],
            modifiers: vec![
                ("Shift + drag", "Pan the camera smoothly"),
                ("Middle-drag", "Temporary Orbit from any active modeling tool"),
                ("Alt + ← / →", "Step backward or forward through camera views"),
            ],
            measurements: None,
        },
        Tool::Pan => ToolGuide {
            steps: &[
                "Drag anywhere in the viewport to slide the view without rotating.",
                "Use the scroll wheel to zoom while keeping alignment.",
            ],
            modifiers: vec![
                ("Shift + Middle-drag", "Temporary Pan from any active tool"),
                ("Alt + ← / →", "Step backward or forward through camera views"),
            ],
            measurements: None,
        },
        Tool::Zoom => ToolGuide {
            steps: &[
                "Drag upward in the viewport to zoom in toward the cursor anchor.",
                "Drag downward to zoom out smoothly.",
            ],
            modifiers: vec![
                ("Shift + Z", "Zoom Extents to frame the whole model"),
                ("Alt + ← / →", "Step backward or forward through camera views"),
            ],
            measurements: None,
        },
        Tool::Flip => ToolGuide {
            steps: &[
                "Select the geometry, group, or component to mirror.",
                "Click one of the colored Red/Green/Blue preview planes to flip.",
            ],
            modifiers: vec![
                ("→ / ← / ↑", "Flip immediately along X, Y, or Z"),
            ],
            measurements: None,
        },
        Tool::OuterShell | Tool::Union | Tool::Intersect | Tool::Trim | Tool::Split => ToolGuide {
            steps: &[
                "Pre-select two solids or click the first solid body.",
                "Click the second solid body (or target solid for Trim).",
                "The boolean result is placed as an editable group.",
            ],
            modifiers: vec![
                ("Esc", "Cancel the first solid selection"),
            ],
            measurements: None,
        },
        Tool::GrainDirection => ToolGuide {
            steps: &[
                "Click a board edge, face, or part to set the wood grain axis.",
                "Review grain guides across the assembly in the viewport.",
            ],
            modifiers: vec![
                ("→ / ← / ↑", "Lock grain direction to X, Y, or Z"),
                ("Esc", "Clear pending anchor or exit tool"),
            ],
            measurements: None,
        },
        Tool::Walk => ToolGuide {
            steps: &[
                "Click a floor face to place your eye level on that surface.",
                "Move with WASD or arrow keys and look around with the mouse.",
            ],
            modifiers: vec![
                ("Shift / Space / Alt", "Crouch, jump, or sit / stand"),
                ("Esc", "Exit Walk and restore previous camera"),
            ],
            measurements: None,
        },
    }
}

impl BenchUpApp {
    pub(super) fn instructor_contents(&mut self, ui: &mut egui::Ui) {
        let colors = Palette::for_ui(ui);
        let mac = ui.ctx().os() == egui::os::OperatingSystem::Mac;
        let zh = benchup_core::i18n::locale() == Locale::Zh;
        let guide = tool_guide(self.tool, mac, zh);
        let shortcut = shortcut_input::key_label(self.general_settings.tool_shortcut(self.tool));

        egui::Frame::new()
            .fill(colors.canvas)
            .stroke(Stroke::new(1., colors.border))
            .corner_radius(5)
            .inner_margin(10)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    let (rect, _) = ui.allocate_exact_size(egui::vec2(44., 44.), Sense::hover());
                    ui.painter().rect_filled(rect, 6, colors.surface);
                    ui.painter().rect_stroke(
                        rect,
                        6,
                        Stroke::new(1., colors.border),
                        egui::StrokeKind::Inside,
                    );
                    icons::ui_tool(ui.painter(), rect.shrink(6.), self.tool);
                    ui.add_space(6.);
                    ui.vertical(|ui| {
                        ui.text_label(RichText::new(self.tool.label()).size(14.).strong());
                        if !shortcut.is_empty() {
                            egui::Frame::new()
                                .fill(colors.surface)
                                .stroke(Stroke::new(1., colors.border))
                                .corner_radius(4)
                                .inner_margin(egui::Margin::symmetric(6, 2))
                                .show(ui, |ui| {
                                    ui.text_label(
                                        RichText::new(shortcut)
                                            .monospace()
                                            .size(11.)
                                            .color(colors.accent),
                                    );
                                });
                        }
                    });
                });
            });

        ui.add_space(6.);
        ui.add(crate::natural_text::Label::new(
            RichText::new(self.tool.instructions()).size(12.).color(colors.muted),
        ).wrap());

        ui.add_space(8.);
        ui.text_label(RichText::new(tr!("instructor.how_to_use")).strong());
        for (index, step) in guide.steps.iter().enumerate() {
            ui.horizontal_top(|ui| {
                ui.text_label(
                    RichText::new(format!("{}.", index + 1))
                        .strong()
                        .size(12.)
                        .color(colors.accent),
                );
                ui.add(crate::natural_text::Label::new(RichText::new(*step).size(12.)).wrap());
            });
        }

        if !guide.modifiers.is_empty() {
            ui.add_space(8.);
            ui.text_label(RichText::new(tr!("instructor.modifiers")).strong());
            let mut table = InspectorTable::new(
                ui.available_width(),
                [Column::flex(0.42), Column::flex(0.58)],
            )
            .centered()
            .striped();
            table.header(ui, [tr!("instructor.key"), tr!("instructor.action")]);
            for (index, (key, effect)) in guide.modifiers.iter().enumerate() {
                table.row(ui, ("instructor_mod", self.tool as usize, index), |col, ui| {
                    if col == 0 {
                        ui.text_label(
                            RichText::new(*key)
                                .monospace()
                                .size(11.)
                                .color(colors.accent),
                        );
                    } else {
                        ui.add(
                            crate::natural_text::Label::new(RichText::new(*effect).size(12.))
                                .wrap(),
                        );
                    }
                });
            }
        }

        if let Some(examples) = guide.measurements {
            ui.add_space(8.);
            ui.text_label(RichText::new(tr!("instructor.measurements")).strong());
            ui.add(crate::natural_text::Label::new(
                RichText::new(if zh {
                    "随时可输入精确数值或算式并按回车确认："
                } else {
                    "Type exact values or formulas at any time and press Enter:"
                })
                .size(12.)
                .color(colors.muted),
            ).wrap());
            egui::Frame::new()
                .fill(colors.canvas)
                .stroke(Stroke::new(1., colors.border))
                .corner_radius(4)
                .inner_margin(egui::Margin::symmetric(8, 5))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.text_label(RichText::new(examples).monospace().size(11.));
                });
        }
    }
}
