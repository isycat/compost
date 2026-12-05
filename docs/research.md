# Supplementary research

## FerroUI rendering

FerroUI's Vello port describes a WebGL2 hybrid path and a CPU-backed Canvas 2D path. The hybrid renderer uploads CPU-generated images for effects its draw interface cannot express. Its browser fallback chooses the canvas context before creation. A canvas that has acquired a WebGL context needs replacement or another presentation surface to switch to Canvas 2D. Context loss remains an open problem in that design. [FerroUI Vello backend notes](https://github.com/wieslawsoltes/FerroUI/blob/main/docs/porting/vello-backend.md)

For Compost, inventory registered pipelines that require compute or unavailable downlevel capabilities. Test a render-pass alternative for one representative effect and a CPU-generated texture for another. Use equivalent scenes to check screenshot fidelity, frame time, resource use and recovery when the browser drops the context. Keep the default GPU path in the comparison. Adopt techniques only once they address measured compatibility gaps.

FerroUI's runtime inspector is a candidate for a later developer-tooling review. Start with the handles and measurements exposed by Compost's headless and profiling facilities, then compare how an inspector captures selection, live tree updates and property metadata. [FerroUI source](https://github.com/wieslawsoltes/FerroUI)
